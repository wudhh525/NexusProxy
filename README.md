# NexusProxy · 星枢代理

Windows 与 Android 双平台代理客户端，使用 Mihomo 和 Xray，支持节点导入、订阅管理、分流规则、延迟与下载测试、出口查询和线路诊断。

| 平台 | 版本 | 网络接入 | 安装包选择 |
| --- | --- | --- | --- |
| Windows x64 | 0.5.19 | 系统代理或本地端口 | [安装版](https://github.com/wudhh525/NexusProxy/releases/download/win-0.5.19-android-0.7.6/NexusProxy-0.5.19-Setup-x64.exe) · [便携版](https://github.com/wudhh525/NexusProxy/releases/download/win-0.5.19-android-0.7.6/NexusProxy-0.5.19-x64.exe) |
| Android 10 及以上 | 0.7.10 | Android VpnService，支持按应用分流 | [多数手机选 arm64-v8a](https://github.com/wudhh525/NexusProxy/releases/download/android-0.7.10/NexusProxy-0.7.10-android-arm64-v8a.apk) · [通用版](https://github.com/wudhh525/NexusProxy/releases/download/android-0.7.10/NexusProxy-0.7.10-android-universal.apk) · [其他架构](https://github.com/wudhh525/NexusProxy/releases/tag/android-0.7.10) |

[版本记录](CHANGELOG.md) · [发布页](https://github.com/wudhh525/NexusProxy/releases)

## 使用

1. 在节点中心导入自己的节点或订阅，使用延迟测试确认可用性。下载测试会实际消耗流量。
2. 选择节点和路由模式。Windows 开启系统代理，Android 首次使用时确认系统 VPN 授权。
3. Android「设置 → 网络 → 应用分流」：白名单仅接管勾选应用，黑名单让勾选应用绕过 VPN。名单分别保存；列表可筛选全部、已选、未选及用户 / 系统应用。「全选结果」「移除结果」针对过滤后的所有页，保存前可撤销或取消。图标来自系统可见的启动器应用，不上传应用列表。
   - 如果只想让勾选的应用走代理，选「白名单 → 选择应用 → 保存名单 → 仅名单内全局代理」。选择「按规则分流」时，接管的应用仍可能命中国内直连规则。
   - 如需改用黑名单：断开 VPN，在「黑名单 → 选择应用」中点「按白名单反选」，或先只勾选想进入 VPN 的应用再点「反选全部」。核对预览，点「应用反选 → 保存名单」。想让接管的流量都走代理时选择「名单外全局代理」。白名单不会改变。
   - 两种黑名单反选都跨全部页，不受当前筛选影响。反选只自动加入当前用户可见且能核验的启动器应用，按共享 UID 一起处理。新安装应用、未列出服务仍默认进入 VPN，与严格白名单不同。未识别的旧包名不会自动删除，请在连接前核对。
   - [Android 上的 Gemini 由 Google 应用托管](https://support.google.com/gemini/answer/13594961?hl=zh-Hans)。保存时可确认加入 Google 应用；Google Play 服务仅在需要时选择。加入后接管的是整个应用，包含它代其他应用发出的请求，不会自动添加。外部浏览器也需要单独选择。
   - 「白名单网页兼容」默认开启。只为白名单 VPN 网络设置本机 HTTP 代理，仍由同一个内核分流，不改 Wi-Fi 代理。检测到原网络已有代理时跳过。应用可能忽略代理提示；若应用拒绝 HTTP 代理可关闭此项。
   - 修改名单前先断开 VPN。**旧连接可能继续沿用原线路，即使网页已经可以访问。** 如果要求从首次请求就按新名单走，请先保存工作，从「核对名单 → 应用信息」停止目标应用，连上后再打开，无需清除数据。名单中有不可用的包名时，按提示核对后再连接。
4. Windows 和 Android 都支持两种地区分流预设。「绕过大陆」未命中时默认代理；「境外名单」只将已收录的境外域名交给主线路，其余默认直连，包括未识别的境外 IP。两种策略均优先应用自定义和 AI 规则。Windows 在「分流规则 → 实测分流」查看真实请求的命中规则和出口，Android 在「诊断 → 分流诊断 → 实测出口」查看。Windows 已加载地区库时可在两个预设间在线切换，切换只影响新连接。系统代理不接管忽略代理设置的程序。
5. Android 在「设置 → 内核」一键更新，系统会逐个请求安装确认。arm64-v8a 和 x86_64 支持双内核，32 位设备只更新 Mihomo。也可先联网检查版本，再导入与该版本及架构对应的官方压缩包。
6. 更新后可在各内核卡片上「回滚内核」，包括首次升级回到内置版。回滚后不自动重装该版本；若新版仍在设备上，可直接「切回新版」。切换正在使用的内核会短暂重连。
7. Android「分流 → 绕过大陆」默认在国内 IP 复核时用系统或国内 DNS 解析未分类域名，境外库命中的域名仍交给主线路。希望未分类域名也通过代理查询时，选「代理复核」。如遇图片白屏，可断开后选「国内真实 IP」（需要内核 DNS），再连接。此选项下国内 DNS 仍本地解析，切全局后新连接走代理。
8. 「诊断 → 分流诊断 → 测抖音」显示公开服务和图片域名的实际出口，并读取一张小图标。它不登录账号，也不读取评论；HTTP 403 / 404 只表示收到响应。

## 分流资源

- 打开「分流规则 → 分流资源」。完整名单使用 GeoSite geolocation-!cn；精简名单参考 [v2rayNG 的境外名单](https://github.com/2dust/v2rayNG/blob/49a17b3da81381fd7e22a23617f71a6bb4988831/V2rayNG/app/src/main/assets/custom_routing_black)，使用 Google、GFW、GreatFire。只选其一，不把两份重叠的名单叠加。修改名单或 IP 选项需先断开，更新已加载的资源无需断开。
- 两套名单都适用于「绕过大陆」与「境外名单」，区别在于未命中时的默认出口。优先级：局域网与本机 → 手动规则 → AI → 国内域名和已知国内 IP → 可选境外服务 IP → 境外域名 → 预设兜底。「绕过大陆」会再解析未知域名做国内 IP 复核，「境外名单」则直接直连。IP 段可能由多个网站共用，因此境外服务 IP 补充默认关闭。
- 参考 [FlClash 的资源管理](https://github.com/concord-net/FlClash/blob/3bd22c49e67c1ae805a6278d102bd317435ad844/lib/providers/actions/geo_resource.dart)，提供按需加载、资源明细和可选每日更新。实际规则取自 [MetaCubeX/meta-rules-dat](https://github.com/MetaCubeX/meta-rules-dat/tree/meta/geo)，采用 Mihomo 原生 MRS。没有额外下载整套 MMDB / ASN；资源页中的条数是规则条目，不是 IP 地址个数或实际命中次数。

## 代码与构建

- `src/`、`desktop/`：Vue 桌面界面和 Tauri / Rust 后端。
- `android/ui/`、`android/app/`：移动界面、Java 服务及网络逻辑。
- `shared/`：共用分享模块、分流资源目录及明细组件。两端在仓库根目录共用 npm 依赖。
- `rules/`、`android/rules/`：两端各自的初始规则。构建依赖的内核及第三方库随对应项目保存，许可证见各目录的 LICENSE 文件。

在 Windows 上使用 PowerShell 7、Node.js 22.12+。从仓库根目录执行：

```powershell
npm.cmd ci
npm.cmd run win
```

Windows 构建另需 Rust MSVC 工具链和 Visual Studio C++ 构建工具。便携程序生成在 `desktop/target/release/nexus-proxy.exe`。正式安装包及更新清单由持有原更新私钥的维护者执行 `./desktop/package.ps1` 生成。

Android 构建另需 JDK 17+、Python 3。执行 `./android/build.ps1`，脚本下载并校验指定 Android SDK 工具，产物在 `android/bin/`。正式签名依赖原签名环境，缺少签名材料时脚本会停止，不会自动换签。

## 发布与隐私

在应用更新设置中填写对应的清单地址：

- Windows：`https://github.com/wudhh525/NexusProxy/releases/latest/download/windows-x64.json`
- Android：`https://github.com/wudhh525/NexusProxy/releases/latest/download/android.json`

发布时请在最新 Release 中保留两份清单。Windows 安装版需与签名清单一起发布；Android 清单可使用同目录文件名或指向对应版本 APK 的 HTTPS 地址。

不要提交签名目录、订阅链接、节点配置、访问令牌或运行日志。请在仓库外单独保管签名材料。仓库中的 `desktop/updates.pub` 是更新验证公钥。
