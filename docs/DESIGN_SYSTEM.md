# 设计体系

## 工业风设计语言

参考 [pearl-compute.pages.dev](https://pearl-compute.pages.dev/) 设计风格：

- **无圆角**：`border-radius: 0` 全局覆盖
- **等宽字体**：IBM Plex Mono / JetBrains Mono，数字使用 `tabular-nums`
- **标签风格**：`text-[10px] tracking-wider uppercase text-muted`
- **边框分隔**：无阴影，纯 `border border-border`
- **紧凑布局**：高信息密度，一屏展示

## 色板

| Token | 暗色 | 亮色 | 用途 |
|---|---|---|---|
| background | `#0d0d0d` | `#f5f5f5` | 最深底色 |
| surface | `#141414` | `#ffffff` | 面板/卡片 |
| border | `#222222` | `#e0e0e0` | 边框 |
| primary | `#00e5ff` | `#00b8d4` | 强调色（cyan） |
| muted | `#666666` | `#888888` | 标签/次要文字 |
| foreground | `#e5e7eb` | `#1a1a1a` | 主文字 |
| success | `#10b981` | `#10b981` | 涨/在线/买入 |
| destructive | `#ef4444` | `#ef4444` | 跌/离线/卖出 |
| warning | `#fbbf24` | `#fbbf24` | 警告 |

## 主题切换

支持三种模式，通过顶栏右侧按钮组切换：

- ☀ 亮色模式
- ☾ 暗色模式
- ◉ 跟随系统（默认）

实现：`next-themes` + `.dark` 类选择器 + CSS 变量

## 前端组件规范

统一使用 shadcn/ui 组件，不混用原始 HTML 元素：

| 用途 | 组件 |
|---|---|
| 表格 | `DataTable`（基于 `Table` 系列） |
| 表单 | `Input`、`Select`、`Button`、`Label` |
| 布局 | `Card`、`Tabs`、`Dialog`、`Sheet` |
| 展示 | `Badge` |
| 主题 | `ThemeToggle`（3 按钮并排组） |
