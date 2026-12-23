# The same lines from Python's re and from modules/re.py: run it with both and compare.
import re

T = "The Quick brown fox, 12 apples and 345 pears; key=\"val\" name='x_1' <a b=\"1\" c=\"\"/> END end"
P = [r"\d+", r"[a-z]+", r"(\w+)=\"([^\"]*)\"", r"o", r"x*", r"[0-9]*", r"\s*,\s*", r"(a)(p*)", r"b=\"([^\"]*)\"\s+c", r"(q)?u", r"^The", r"END$", r"[^ ]+", r"a.*s", r"a.*?s", r"\w+$", r"zzz", r"(?:ap|pe)[a-z]+", r"e+n?d", r"[A-Z][a-z]+", r"\S+;"]
n = 0


def show(*a):
    global n
    n += 1
    print("RT", n, repr(a))


J = "名前 = ハルカ, 点 = 120 (日本語 abc)"
for p in (r"\d+", r"(\w+)\)", r"= ([^,]+)", r"abc"):
    show([(m.group(), m.groups(), m.span()) for m in re.finditer(p, J)], re.findall(p, J), re.split(p, J), re.sub(p, lambda m: "<" + m[0] + ">", J))
    m = re.compile(p).search(J, 9)
    show(m and m.span())
show(re.sub(r"(\w+)=(\w+)", r"\2=\1", "a=b c=d"), re.sub(r"(A)=(\w+)", r"\g<2>=\1!", "a=b c=d", flags=re.I))
for p in P:
    for f in (0, re.IGNORECASE):
        show(p, int(f), re.findall(p, T, f))
        show([m.span() for m in re.finditer(p, T, f)])
        for g in (re.search, re.match, re.fullmatch):
            m = g(p, T, f)
            show(m and (m.group(), m.group(0), m.groups(), m.span(), m.start(), m.end()))
    c = re.compile(p)
    show(c.findall(T), c.pattern)
    if p not in ("x*", "[0-9]*"):
        show(re.sub(p, "<>", T), re.sub(p, "", T, count=1), re.split(p, T), re.split(p, T, maxsplit=2))
        show(re.sub(p, lambda m: "[" + m.group(0).upper() + "]", T))
show(re.findall("a|b", "cabbage"), re.escape("a.b*c d"), re.search(r"(\d+)-(\d+)", "x 10-20").group(1, 2))
show(re.findall(r"end", T, re.I | re.M), re.sub("END", "z", T, flags=re.I))
# Long texts: what a .tmx with models in it looks like
big = '<x>\n <property name="a" value="1"/>\n <property name="glb_bundle" value="' + "QUJD" * 60000 + '"/>\n <property name="b" value=""/>\n</x>'
d = re.findall(r'<property name="([^"]+)" value="([^"]*)"\s*/>', big)
show([(k, len(v), v[:8], v[-4:]) for k, v in d])
show(len(re.findall(r"[A-Z]+", big)), len(re.sub(r"\s+", " ", " a" * 3000)), re.search(r"value=\"(\w*)\"/>\n </x>", big))
print("RT end")
