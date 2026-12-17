# 项目索引

本仓库通过 git submodule 关联所有实现项目。这里记录每个项目的定位、领域与状态。

## 子模块一览

| 子模块路径 | 仓库 | 领域 | 说明 |
|---|---|---|---|
| `projects/skylyn-vera20k` | 相邻目录 `../skylyn-vera20k` | 红色警戒2 / VERA20K（Phobos MOD） | 第一个落地领域；Alpha 01 独立化切片 |

## 新增一个实现项目

1. 在实现仓库确认已提交（子模块记录的是具体 commit，不能指向未提交状态）。
2. 本仓库执行：
   ```bash
   git submodule add <repo-url> projects/skylyn-<game>
   ```
3. 在项目索引表中补一行，写清领域与定位。
4. 在本仓库提交，记录子模块指针。

## 子模块 URL 说明

当前 `projects/skylyn-vera20k` 用**相对路径** `../skylyn-vera20k` 关联，因此本仓库与实现仓库需保持相邻目录布局：

```text
E:/Projects/
  skylyn/              # 本仓库
  skylyn-vera20k/      # 子模块源
```

好处是纯本地组织时无需远程即可工作。将来实现仓库推送到 GitHub 后，把 `.gitmodules` 里的 `url` 改成远程 URL，即可解除相邻目录的约束：

```ini
[submodule "projects/skylyn-vera20k"]
	path = projects/skylyn-vera20k
	url = https://github.com/HaoJun0823/skylyn-vera20k.git
```

改完运行 `git submodule sync --recursive` 生效。

## 仓库分工原则

- **本仓库（skylyn）**：只放设计思想、架构原则、命名规范、项目索引、决策记录。不放实现代码，不放对局数据。
- **实现仓库（skylyn-<game>）**：放该领域的全部代码、测试、文档、归档数据。自己独立演进。
- **上游参考**：如 `vera20k-autoplay-v4` 是上游工作树，作为参考与来源考据，不作为子模块（它体量巨大且不属于 SkyLyn 自身的产出）。
