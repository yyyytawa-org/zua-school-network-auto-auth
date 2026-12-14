# 郑航龙子湖校区校园网自动认证

> [!warning]
> 本项目 Big powered by DeepSeek,酌情使用.不提供任何售后服务.本文档也不全.

## 对比

---

|   表头   |                   本工具                    |       其他工具       |
| :------: | :-----------------------------------------: | :------------------: |
| 内存占用 |  Windows 约 1-2 MB,Android 900 KB 私有脏页  |         较多         |
|   GUI    |                     无                      |       大部分有       |
| 适用平台 | Windows,Android,macOS(未测试),Linux(未测试) | 大部分只适配 Windows |
|  便利性  |            对于新手便利性非常差             |          好          |

---

## 使用方法

本程序配置依赖于环境变量,会校验是否在校园网环境内,Windows 系统 WLAN 环境下仅匹配 SSID,有线网络则匹配网关地址.同时所有平台构建均会校验重定向链接是否为校园网认证服务器,如果不是则不会 POST 认证请求.

需要的环境变量如下:

```env
CAMPUS_USER = '<你的校园网账号>'
CAMPUS_PASS = '<校园网密码>'
CAMPUS_AUTH_HOST = '202.196.169.166' # 校园网网关地址
TARGET_SSID = 'ZUA-Student'
CAMPUS_GATEWAY_PREFIX = '10.13.0.' # (我这边测出来有线网是 10.13.0.x)
MOBILE = '0' # 是否为手机设备,如果不写则安卓默认为 1,其他平台默认为 0
DEBUG = '1' # 调试模式
```

请配置环境变量后启动程序,Android 请使用 adb shell 运行.

### 开机自启

Windows: NSSM 或者计划任务实现开启自启  
Linux: systemd  
macOS: luncherd  
Android: Magisk/KernelSU service.d~~一般安卓设备也不关机吧,本程序没那么容易被系统杀掉~~

## 相关脚本

~~我写的太烂了,告辞.建议丢给 AI 写.~~

deploy.py 是 PC 一键部署到安卓设备的,脚本附带一些简陋的管理功能.

## 程序原理

建议丢给 AI 阅读.

## 编译

```shell
cargo build --release
```

编译后文件在 `target/release` 如需要其他平台请自行交叉编译.
