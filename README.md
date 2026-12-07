# TheTalosPrincipleSolver

[![CI](https://github.com/HMBSbige/TheTalosPrincipleSolver/actions/workflows/ci.yml/badge.svg)](https://github.com/HMBSbige/TheTalosPrincipleSolver/actions/workflows/ci.yml)

《塔罗斯的法则》印记谜题求解器，谜题是一个多格骨牌铺砖问题：用给定数量的七种四格骨牌恰好铺满 R×C 棋盘，块可旋转、不可镜像

## 算法

- 位棋盘深度优先搜索，总在第一个空格分支
- 格子沿短边编号，窄长棋盘也很快
- 失败记忆：已证明无解的状态压成 64 位键记录
- 剪枝：空白连通区域格数须为 4 的倍数
- 根部不变量：着色奇偶、行列余数计数，多数无解题无需搜索
- 耗时较长时自动并行，结果确定
