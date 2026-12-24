# NexusProxy · 星枢代理

Windows 与 Android 双平台代理客户端，使用 Mihomo 和 Xray，支持节点导入、订阅管理、分流规则、延迟与下载测试、出口查询和线路诊断。

| 平台 | 版本 | 网络接入 | 安装包选择 |
| --- | --- | --- | --- |
| Windows x64 | 0.5.13 | 系统代理或本地端口 | Setup 安装版或便携 EXE |
| Android 10 及以上 | 0.7.1 | Android VpnService，支持按应用分流 | 多数手机选 arm64-v8a；不确定架构时选 universal |

[版本记录](CHANGELOG.md) · [发布页](https://github.com/wudhh525/NexusProxy/releases)

## 使用

1. 在节点中心导入自己的节点或订阅，使用延迟测试确认可用性。下载测试会实际消耗流量。
2. 选择节点和路由模式。Windows 开启系统代理，Android 首次使用时确认系统 VPN 授权。
3. Android 白名单只接管勾选应用，黑名单不接管勾选应用。进入 VPN 的流量再按路由规则处理。

## 代码与构建

- `src/`、`desktop/`：Vue 桌面界面和 Tauri / Rust 后端。
- `android/ui/`、`android/app/`：移动界面、Java 服务及网络逻辑。
- `shared/`：共用分享模块。两端在仓库根目录共用 npm 依赖。
- `rules/`、`android/rules/`：两端各自的初始规则。构建依赖的内核及第三方库随对应项目保存，许可证见各目录的 LICENSE 文件。

在 Windows 上使用 PowerShell 7、Node.js 22.12+。从仓库根目录执行：

```powershell
npm.cmd ci
npm.cmd run win
```

Windows 构建另需 Rust MSVC 工具链和 Visual Studio C++ 构建工具。便携程序生成在 `desktop/target/release/nexus-proxy.exe`。正式安装包及更新清单由持有原更新私钥的维护者执行 `./desktop/package.ps1` 生成。

Android 构建另需 JDK 17+、Python 3。执行 `./android/build.ps1`，脚本下载并校验指定 Android SDK 工具，产物在 `android/bin/`。正式签名依赖原签名环境，缺少签名材料时脚本会停止，不会自动换签。

## 发布与隐私

将安装包和对应更新清单作为同一个 Release 的附件发布。Windows 使用 `windows-x64.json`，Android 使用按架构列出 APK 的 JSON 清单。客户端须能通过 HTTPS 直接读取清单及同目录安装包；私有仓库不能直接作为匿名更新源。

不要提交签名目录、订阅链接、节点配置、访问令牌或运行日志。请在仓库外单独保管签名材料。仓库中的 `desktop/updates.pub` 是更新验证公钥。
