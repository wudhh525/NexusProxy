// This process observes only the TLS handshake on the requested HY2 UDP
// endpoint. It never receives the proxy password or sends an HTTP request.
package main

import (
	"context"
	"crypto/rand"
	"crypto/sha256"
	"crypto/tls"
	"encoding/hex"
	"encoding/json"
	"errors"
	"github.com/quic-go/quic-go"
	"golang.org/x/crypto/blake2b"
	"io"
	"net"
	"os"
	"time"
)

type request struct {
	IPs     []string
	Ports   []int
	SNI     string
	ALPN    []string
	ObfsKey string
}
type result struct {
	Pin      string `json:"pin"`
	Verified bool   `json:"verified"`
}

type salamander struct {
	net.PacketConn
	key []byte
}

func (s *salamander) mask(p []byte) {
	key := blake2b.Sum256(append(s.key[:len(s.key):len(s.key)], p[:8]...))
	for i := range p[8:] {
		p[i+8] ^= key[i%32]
	}
}
func (s *salamander) WriteTo(p []byte, to net.Addr) (int, error) {
	b := make([]byte, len(p)+8)
	if _, e := rand.Read(b[:8]); e != nil {
		return 0, e
	}
	copy(b[8:], p)
	s.mask(b)
	_, e := s.PacketConn.WriteTo(b, to)
	if e != nil {
		return 0, e
	}
	return len(p), nil
}
func (s *salamander) ReadFrom(p []byte) (int, net.Addr, error) {
	b := make([]byte, len(p)+8)
	for {
		n, a, e := s.PacketConn.ReadFrom(b)
		if e != nil {
			return 0, nil, e
		}
		if n <= 8 {
			continue
		}
		s.mask(b[:n])
		return copy(p, b[8:n]), a, nil
	}
}
func observe(ctx context.Context, d request, addr *net.UDPAddr) result {
	var none result
	network := "udp6"
	if addr.IP.To4() != nil {
		network = "udp4"
	}
	sock, e := net.ListenPacket(network, ":0")
	if e != nil {
		return none
	}
	defer sock.Close()
	if d.ObfsKey != "" {
		sock = &salamander{sock, []byte(d.ObfsKey)}
	}
	c, e := quic.Dial(ctx, sock, addr, &tls.Config{ServerName: d.SNI, NextProtos: d.ALPN, MinVersion: tls.VersionTLS13}, &quic.Config{HandshakeIdleTimeout: 3500 * time.Millisecond, InitialPacketSize: 1200, DisablePathMTUDiscovery: true})
	var der []byte
	if e != nil {
		var rejected *tls.CertificateVerificationError
		if !errors.As(e, &rejected) || len(rejected.UnverifiedCertificates) == 0 {
			return none
		}
		der = rejected.UnverifiedCertificates[0].Raw
	} else {
		defer c.CloseWithError(0, "")
		chain := c.ConnectionState().TLS.PeerCertificates
		if len(chain) == 0 {
			return none
		}
		der = chain[0].Raw
	}
	sum := sha256.Sum256(der)
	return result{hex.EncodeToString(sum[:]), e == nil}
}
func run() result {
	var d request
	if json.NewDecoder(io.LimitReader(os.Stdin, 32768)).Decode(&d) != nil || len(d.IPs) > 2 || len(d.Ports) > 2 || d.SNI == "" {
		return result{}
	}
	if len(d.ALPN) == 0 {
		d.ALPN = []string{"h3"}
	}
	ctx, cancel := context.WithTimeout(context.Background(), 6*time.Second)
	defer cancel()
	results := make(chan result, 4)
	count := 0
	for _, port := range d.Ports {
		if port < 1 || port > 65535 {
			continue
		}
		for _, host := range d.IPs {
			ip := net.ParseIP(host)
			if ip == nil || ip.IsMulticast() || ip.IsUnspecified() {
				continue
			}
			delay := time.Duration(count) * 300 * time.Millisecond
			count++
			go func() {
				select {
				case <-time.After(delay):
				case <-ctx.Done():
					return
				}
				results <- observe(ctx, d, &net.UDPAddr{IP: ip, Port: port})
			}()
		}
	}
	for range count {
		select {
		case <-ctx.Done():
			return result{}
		case v := <-results:
			if v.Pin != "" {
				return v
			}
		}
	}
	return result{}
}
func main() { json.NewEncoder(os.Stdout).Encode(run()) }
