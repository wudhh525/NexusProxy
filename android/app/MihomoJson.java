package app.nexusproxy.mobile;

/** Adapt Android JSONStringer's quoted slashes to the YAML reader used by Mihomo. */
final class MihomoJson {
    private MihomoJson() {}

    static String encode(String json) {
        if (json.indexOf("\\/") < 0) return json;
        StringBuilder out = new StringBuilder(json.length());
        for (int i = 0; i < json.length(); i++) {
            char c = json.charAt(i);
            if (c == '\\' && i + 1 < json.length()) {
                // Consume an escape as a pair so a literal backslash before '/' is retained.
                char escaped = json.charAt(++i);
                if (escaped != '/') out.append('\\');
                out.append(escaped);
            } else {
                out.append(c);
            }
        }
        return out.toString();
    }
}
