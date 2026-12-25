# Preference

[English](https://github.com/maui-rs/preference/blob/main/README.md) · 简体中文

为 [MAUI](https://maui.rs) 应用保存少量设置，支持布尔值、64 位有符号整数、浮点数、字符串和字符串列表。

## 开始使用

在 MAUI 项目目录下运行以下命令：

```sh
maui add preference
```

## 用法

在视图中通过 `cx.service` 取得插件服务。以下代码使用 MAUI 的应用上下文 `cx`。

```rust
use preference::Preference;

let prefs = cx.service::<Preference>().expect("preference");
let count = prefs.read::<i64>("count").await?.unwrap_or(0);
prefs.set("count", count + 1).await?;
let cache = prefs.cached().await?;
let keys = cache.keys();
```

`cached()` 创建独立缓存，`shared_cache()` 让同一存储的多个副本共享缓存。已有 `CacheValues` 时可传给 `cached_with`，加载当前可见的键值。通过缓存以外的方式写入后，调用 `reload()` 刷新。

## 平台与配置

支持 Android、iOS、macOS、tvOS、watchOS、Windows、Linux、FreeBSD、鸿蒙、Web 和微信小程序。

使用 `Options` 指定存储名称、键前缀和允许访问的键。`edit` 可批量修改，`copy_from` 通过完成标记避免重复迁移。其他进程修改设置后，可调用缓存的 `reload` 重新加载。测试中可使用 `Preference::memory()`。

Android 默认使用 DataStore，也可选择 SharedPreferences。Apple 平台使用 UserDefaults，支持指定 suite。鸿蒙使用 ArkData Preferences，其他桌面平台使用文件存储，Web 和微信小程序使用各自的本地存储接口。

密码和访问令牌请保存在系统安全存储中。

## 调试设置

启用 `devtools` 功能后，可通过 `cx.new(|_| preference::Inspector::new(&prefs))` 将设置面板加入调试界面。面板列出当前服务打开的存储，支持查看类型、新增、修改和删除键值。修改后，已创建的缓存需要调用 `reload`。该功能默认关闭。
