# Veilora

婚纱租赁和销售门店的客资系统。一台 Windows 或 Mac 电脑当主机，其他电脑和手机用浏览器访问，数据保存在自己的电脑上。

A client and rental management system for bridal shops. Runs on one Windows or Mac computer; other computers and phones use it in the browser. The interface is available in Chinese and English.

## 功能

- **客户**：来源、介绍人、客户关系图、分类、标签、跟进记录，支持姓名首字母搜索
- **商品**：婚纱、礼服、头纱等，照片、尺码、租金、押金、库存
- **档期**：自动防止同一件婚纱重复出租，取纱前和归还后可预留整理时间
- **订单**：租赁和销售可在同一张订单，记录收款、押金、归还验收、逾期费、赔偿、退货退款
- **预约和日历**：试纱、取纱、归还、跟进和婚期
- **介绍奖励**：被介绍人付清后自动计算，退款或取消时自动撤销
- **店铺品牌**：自定义 Logo、店名和主题色，亮色和暗色主题
- **数据**：Excel 导入导出，定期自动备份（数据库和 Excel）
- **语言**：中文和英文，可导出语言包修改后再导入
- **访问**：店内局域网扫码访问，外出可用自己的 Cloudflare 隧道
- **账号**：老板、店长、销售三种权限

## 安装

只需要装在一台当主机的电脑上，其他电脑和手机用浏览器访问，不用安装。

- **Windows**：运行 `Veilora-版本-windows-setup.exe`。没有购买代码签名证书，SmartScreen 提示时点“更多信息 → 仍要运行”。
- **Mac**：打开 dmg，把 Veilora 拖到“应用程序”。没有 Apple 开发者签名，第一次打开会被拦下，到“系统设置 → 隐私与安全性”点“仍要打开”。M 系列芯片选 `arm64`，Intel 选 `x64`。

首次使用要在主机上创建老板账号。其他设备连上店里的网络，用浏览器打开“设置 → 手机访问”里的地址，用自己的账号密码登录。

### 不用安装包，从源码启动

需要 [Node.js](https://nodejs.org) 24 或更新版本。下载并解压源码，Windows 双击 `start.bat`，Mac 在终端运行 `sh start.command`。

## 数据

安装版的数据在 `%APPDATA%\Veilora\data`（Windows）或 `~/Library/Application Support/Veilora/data`（Mac），卸载时会保留。源码启动时在项目的 `data` 文件夹：

- `veilora.db`：数据库，包含 Logo 和语言包
- `backups/`：自动备份
- `remote.json`：外出访问设置，含 Cloudflare 令牌，不会进入备份，不要发给别人

环境变量 `VEILORA_DATA` 可以更换数据位置，`PORT` 可以更换端口。

## 开发

```
npm run dev:server   # 后端，改动后自动重启
npm run dev:web      # 前端，http://localhost:5211
npm test             # 测试
npm run check        # 类型检查
npm run build        # 编译前端，改动界面后需要运行
```

- `server/src`：Fastify + SQLite。数据库结构改动要在 `db.ts` 的 `MIGRATIONS` 末尾追加，不要修改已发布的条目。
- `web/src`：Vue 3。文案在 `locales`，中英文的键必须一致，测试会检查。
- `desktop`：桌面程序（Electron），负责启动后端、托盘、开机自启，以及更新的验证和回滚。

### 发布新版本

1. 改 `package.json` 的 `version`，把更新说明写进 `RELEASE_NOTES.md`，提交并推送。
2. 推送版本标签，GitHub Actions 会自动生成 Windows 和 Mac 安装包，放到仓库的 Releases：

   ```
   git tag v0.2.0
   git push origin v0.2.0
   ```

3. 在保存签名私钥的电脑上发布在线更新：

   ```
   npm run dist:update   # 生成签名的更新包
   npm run publish       # 上传 build/installers 到 Cloudflare R2
   ```

要在 R2 上同时提供安装包，先把它们下载到 `build/installers` 再运行 `npm run publish`；版本已经发布过时，用 `npm run publish -- --add-installers` 补传。在本机生成当前系统的安装包：`npm run dist`。

- `package.json` 的 `r2` 是存储桶名和文件夹，`updates` 是它的公开网址。上传使用 `npx wrangler login` 的登录状态，或环境变量 `CLOUDFLARE_API_TOKEN` 和 `CLOUDFLARE_ACCOUNT_ID`。
- 更新包用 `~/.veilora/update-key.pem` 签名。这个私钥不在仓库里，请另存一份：丢失后，已安装的程序无法再在线更新，只能重新安装。
- 一般改动只需要发布在线更新包。改动 `desktop` 后，需要重新发布安装包。
