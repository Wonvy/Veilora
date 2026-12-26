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

安装包、开机自启和在线更新还在开发中，目前需要用下面的方式启动。

## 启动

需要 [Node.js](https://nodejs.org) 24 或更新版本。先点本页的 Code → Download ZIP 下载并解压，首次启动会自动安装依赖，需要联网。

- Windows：双击 `start.bat`
- Mac：在终端运行 `sh start.command`

浏览器会打开 http://localhost:5210 。首次使用必须在主机上创建老板账号。具体用法见系统里的“帮助”。

## 数据

全部数据在 `data` 文件夹：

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
