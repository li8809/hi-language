#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""0.1.17 新增 6 个标准库模块：base32 / fnmatch / fractions / calendar / difflib / primes。
双端 hi/hic 编译运行逐字一致 + 与 Python 标准库参考输出差分一致。
"""
import base64, fnmatch, calendar, datetime, difflib, math, os, subprocess, sys, tempfile
from fractions import Fraction
from pathlib import Path
R = str(Path(__file__).resolve().parents[2])
EXE = ".exe" if sys.platform == "win32" else ""
HI = R + "/bin/hi_v0.1.19" + EXE
HIC = R + "/bin/hic_v0.1.19" + EXE
STD = R + "/stdlib"
FAILED = 0

def run(src, exe):
    d = tempfile.mkdtemp(prefix="std0117_")
    p = d + "/main.hi"
    open(p, "w", encoding="utf-8").write(src)
    outp = d + "/b" + EXE
    r = subprocess.run([exe, "build", p, "-o", outp], cwd=d,
                       capture_output=True, text=True, timeout=60,
                       env=dict(os.environ, HI_STDLIB=STD))
    if r.returncode != 0:
        raise AssertionError(f"编译失败 {exe}: " + (r.stdout + r.stderr)[-600:])
    rr = subprocess.run([outp], cwd=d, capture_output=True, text=True, timeout=20)
    assert rr.returncode == 0, (exe, rr.returncode, rr.stderr)
    return rr.stdout

def check(name, src, expected):
    global FAILED
    e = "\n".join(expected) + "\n"
    a = run(src, HI)
    b = run(src, HIC)
    ok = (a == e and b == e)
    print(f"== {name}: {'PASS' if ok else 'FAIL'} (hi==py:{a==e}, hic==py:{b==e})")
    if not ok:
        FAILED += 1
        print("  PY:", repr(e[:500]))
        print("  HI:", repr(a[:500]))
        print("  HIC:", repr(b[:500]))

CASES = {
'base32': '''use "base32"
def main():
    cases = ["", "f", "fo", "foo", "foob", "fooba", "foobar", "hello world", "1234567890"]
    i = 0
    while i < len(cases):
        e = b32_encode(cases[i])
        d = b32_decode(e)
        print(e, d == cases[i])
        i += 1
    print(b32_encoded_len(0), b32_encoded_len(1), b32_encoded_len(5), b32_encoded_len(10))
''',
'fnmatch': '''use "fnmatch"
def main():
    pats = ["*.hi", "a?c", "[a-z]*.txt", "[!0-9]bc", "a*b*c"]
    names = ["main.hi", "abc", "abc.txt", "1bc", "axxbyyc", "xyz.hi"]
    i = 0
    while i < len(pats):
        j = 0
        while j < len(names):
            print(fnm_match(pats[i], names[j]))
            j += 1
        i += 1
    print(fnm_count("*.hi", names))
    print(fnm_join("*.hi", names))
''',
'fractions': '''use "fractions"
def main():
    print(frac_make(2, 4), frac_make(-6, 8), frac_make(0, 5), frac_make(5, 0))
    print(frac_add("1/2", "1/3"), frac_sub("1/2", "1/3"))
    print(frac_mul("2/3", "3/4"), frac_div("2/3", "4/5"))
    print(frac_cmp("1/2", "2/3"), frac_cmp("3/4", "6/8"))
    print(frac_parse("-6/-8"), frac_num("3/7"), frac_den("3/7"))
    print(frac_float("1/4"))
''',
'calendar': '''use "calendar"
def main():
    print(cal_is_leap(2000), cal_is_leap(1900), cal_is_leap(2024))
    print(cal_days_in_month(2024, 2), cal_days_in_month(2023, 2), cal_days_in_month(2024, 4))
    print(cal_weekday(2024, 1, 1), cal_weekday(2000, 1, 1), cal_weekday(1, 1, 1))
    print(cal_year_days(2024), cal_year_days(2023))
    print(cal_month_day(2024, 2, 0, 0), cal_month_day(2024, 2, 4, 6))
    print(cal_format_month(2024, 2))
''',
'difflib': '''use "difflib"
def main():
    print(diff_lcs_len("abcbdab", "bdcaba"))
    print(diff_lcs("abcbdab", "bdcaba"))
    print(diff_ratio("abc", "abc"))
    print(diff_ratio("abc", "xyz"))
    print(diff_matching_blocks("abcde", "ace"))
''',
'primes': '''use "primes"
def main():
    print(prm_is_prime(2), prm_is_prime(1), prm_is_prime(97), prm_is_prime(100))
    print(prm_next_prime(14), prm_next_prime(2), prm_next_prime(97))
    print(prm_nth_prime(1), prm_nth_prime(10), prm_nth_prime(25))
    print(prm_divisors(12), prm_divisors(36), prm_divisors(1))
    print(prm_factor(360), prm_factor(97), prm_factor(1))
    print(prm_totient(1), prm_totient(12), prm_totient(36), prm_totient(97))
''',
}
CASES_SRC = open(__file__).read()

# base32
cases=['', 'f', 'fo', 'foo', 'foob', 'fooba', 'foobar', 'hello world', '1234567890']
exp=[]
for s in cases:
    e=base64.b32encode(s.encode()).decode()
    exp.append(f'{e} {base64.b32decode(e).decode()==s}')
exp.append(' '.join(str(((n+4)//5)*8) for n in [0,1,5,10]))
check('base32', CASES_SRC.split("'base32': '''")[1].split("'''")[0], exp)

# fnmatch
pats=['*.hi','a?c','[a-z]*.txt','[!0-9]bc','a*b*c']
names=['main.hi','abc','abc.txt','1bc','axxbyyc','xyz.hi']
exp=[str(fnmatch.fnmatchcase(n,p)) for p in pats for n in names]
exp.append(str(sum(1 for n in names if fnmatch.fnmatchcase(n,'*.hi'))))
exp.append(','.join(n for n in names if fnmatch.fnmatchcase(n,'*.hi')))
check('fnmatch', CASES_SRC.split("'fnmatch': '''")[1].split("'''")[0], exp)

# fractions
def fs(f): return str(f.numerator) if f.denominator==1 else f'{f.numerator}/{f.denominator}'
exp=[
 ' '.join([fs(Fraction(2,4)), fs(Fraction(-6,8)), fs(Fraction(0,5)), '0/0']),
 ' '.join([fs(Fraction(1,2)+Fraction(1,3)), fs(Fraction(1,2)-Fraction(1,3))]),
 ' '.join([fs(Fraction(2,3)*Fraction(3,4)), fs(Fraction(2,3)/Fraction(4,5))]),
 f'{(Fraction(1,2)>Fraction(2,3))-(Fraction(1,2)<Fraction(2,3))} {(Fraction(3,4)>Fraction(6,8))-(Fraction(3,4)<Fraction(6,8))}',
 ' '.join([fs(Fraction(-6,-8)), str(Fraction(3,7).numerator), str(Fraction(3,7).denominator)]),
 f'{0.25:.6g}',
]
check('fractions', CASES_SRC.split("'fractions': '''")[1].split("'''")[0], exp)

# calendar
exp=[
 f'{calendar.isleap(2000)} {calendar.isleap(1900)} {calendar.isleap(2024)}',
 f'{calendar.monthrange(2024,2)[1]} {calendar.monthrange(2023,2)[1]} {calendar.monthrange(2024,4)[1]}',
 f'{datetime.date(2024,1,1).weekday()} {datetime.date(2000,1,1).weekday()} {datetime.date(1,1,1).weekday()}',
 f'{366 if calendar.isleap(2024) else 365} {366 if calendar.isleap(2023) else 365}',
 '0 0',
 calendar.month(2024,2).rstrip('\n'),
]
check('calendar', CASES_SRC.split("'calendar': '''")[1].split("'''")[0], exp)

# difflib: LCS 与匹配块
def lcs(a,b):
    m,n=len(a),len(b)
    dp=[[0]*(n+1) for _ in range(m+1)]
    for i in range(m-1,-1,-1):
        for j in range(n-1,-1,-1):
            dp[i][j]=dp[i+1][j+1]+1 if a[i]==b[j] else max(dp[i+1][j],dp[i][j+1])
    return dp[0][0], dp
a,b='abcbdab','bdcaba'
L,dp=lcs(a,b)
blocks=[]
i=j=0; bi=bj=size=0
while i<len(a) and j<len(b):
    if a[i]==b[j]:
        if size==0: bi,bj=i,j
        size+=1; i+=1; j+=1
    else:
        if size>0: blocks.append(f'{bi},{bj},{size};'); size=0
        if dp[i+1][j]>=dp[i][j+1]: i+=1
        else: j+=1
if size>0: blocks.append(f'{bi},{bj},{size};')
blocks.append(f'{len(a)},{len(b)},0')
mb=difflib.SequenceMatcher(None,'abcde','ace').get_matching_blocks()
blocks2=[f'{x.a},{x.b},{x.size};' for x in mb[:-1]]+[f'{mb[-1].a},{mb[-1].b},{mb[-1].size}']
exp=[str(L), 'bdab', f'{2*3/(3+3):.6g}',
     f'{2*0/(3+3):.6g}', ''.join(blocks2)]
check('difflib', CASES_SRC.split("'difflib': '''")[1].split("'''")[0], exp)

# primes
def isprime(n):
    if n<2: return False
    d=2
    while d*d<=n:
        if n%d==0: return False
        d+=1
    return True
def nextprime(n):
    x=n+1
    while not isprime(x): x+=1
    return x
def nth(n):
    x=1
    for _ in range(n): x=nextprime(x)
    return x
def divisors(n):
    return ','.join(str(i) for i in range(1,n+1) if n%i==0)
def factor(n):
    out=[]; d=2
    while d*d<=n:
        while n%d==0: out.append(str(d)); n//=d
        d+=1
    if n>1: out.append(str(n))
    return '*'.join(out)
def totient(n):
    r=n; d=2
    while d*d<=n:
        if n%d==0:
            while n%d==0: n//=d
            r-=r//d
        d+=1
    if n>1: r-=r//n
    return r
exp=[
 ' '.join(str(isprime(n)) for n in [2,1,97,100]),
 ' '.join(str(nextprime(n)) for n in [14,2,97]),
 ' '.join(str(nth(n)) for n in [1,10,25]),
 ' '.join([divisors(12),divisors(36),divisors(1)]),
 ' '.join([factor(360),factor(97),factor(1)]),
 ' '.join(str(totient(n)) for n in [1,12,36,97]),
]
check('primes', CASES_SRC.split("'primes': '''")[1].split("'''")[0], exp)

if FAILED:
    raise SystemExit(f"{FAILED} 个模块差分失败")
print("ALL 6 NEW STDLIB MODULES PASSED (hi == hic == Python stdlib)")
