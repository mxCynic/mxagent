#!/usr/bin/env python3
# -*- coding: utf-8 -*-

"""
斐波那契数列计算器
支持多种实现方式
"""


def fib_recursive(n):
    """递归方式 - 简单但效率低（O(2^n)）"""
    if n <= 0:
        return 0
    elif n == 1:
        return 1
    else:
        return fib_recursive(n - 1) + fib_recursive(n - 2)


def fib_iterative(n):
    """迭代方式 - 高效（O(n)）"""
    if n <= 0:
        return 0
    a, b = 0, 1
    for _ in range(n):
        a, b = b, a + b
    return a


def fib_dp(n):
    """动态规划方式 - 带缓存（O(n)）"""
    if n <= 0:
        return 0
    dp = [0] * (n + 1)
    dp[1] = 1
    for i in range(2, n + 1):
        dp[i] = dp[i - 1] + dp[i - 2]
    return dp[n]


def fib_generator(n):
    """生成器方式 - 生成前 n 个斐波那契数"""
    a, b = 0, 1
    for _ in range(n):
        yield a
        a, b = b, a + b


def print_fib_sequence(n):
    """打印前 n 个斐波那契数"""
    print(f"前 {n} 个斐波那契数：")
    for i, val in enumerate(fib_generator(n)):
        print(f"F({i}) = {val}")


def main():
    print("斐波那契数列计算器")
    print("=" * 30)

    try:
        n = int(input("请输入一个非负整数 n："))
        if n < 0:
            print("请输入非负整数！")
            return

        print(f"\nF({n}) 的计算结果：")
        print(f"  迭代法：     {fib_iterative(n)}")
        print(f"  动态规划法： {fib_dp(n)}")

        # 递归法只在小数值时使用（n <= 30），避免耗时过长
        if n <= 30:
            print(f"  递归法：     {fib_recursive(n)}")
        else:
            print(f"  递归法：     跳过（n 太大，递归效率过低）")

        print()
        print_fib_sequence(min(n + 1, 20))  # 最多显示前 20 个

    except ValueError:
        print("请输入有效的整数！")


if __name__ == "__main__":
    main()
