"""Lenient JSON for D2R's UI layout files (// comments, trailing commas).

loads() keeps key order; numbers become int when the token is a plain integer,
otherwise Raw (the token text as written, so 1.16 stays "1.16"). dumps() writes
4-space indented JSON with "\\n" line ends. tuner/src/build/ljson.rs is the Rust
port and must produce the same bytes.
"""


class Raw(str):
    """A non-integer number kept as its source text."""


def loads(text):
    if text.startswith("﻿"):
        text = text[1:]
    p = _Parser(text)
    v = p.value()
    p.ws()
    if p.i != len(text):
        raise ValueError(f"json: trailing data at {p.i}")
    return v


class _Parser:
    def __init__(self, t):
        self.t, self.i = t, 0

    def ws(self):
        t = self.t
        while self.i < len(t):
            c = t[self.i]
            if c in " \t\r\n":
                self.i += 1
            elif t.startswith("//", self.i):
                j = t.find("\n", self.i)
                self.i = len(t) if j < 0 else j + 1
            elif t.startswith("/*", self.i):
                j = t.find("*/", self.i + 2)
                if j < 0:
                    raise ValueError("json: unclosed comment")
                self.i = j + 2
            else:
                break

    def err(self, what):
        return ValueError(f"json: {what} at {self.i}")

    def value(self):
        self.ws()
        t = self.t
        if self.i >= len(t):
            raise self.err("unexpected end")
        c = t[self.i]
        if c == "{":
            self.i += 1
            out = {}
            while True:
                self.ws()
                if t[self.i] == "}":
                    self.i += 1
                    return out
                if t[self.i] != '"':
                    raise self.err("expected key")
                k = self.string()
                self.ws()
                if t[self.i] != ":":
                    raise self.err("expected ':'")
                self.i += 1
                out[k] = self.value()
                self.ws()
                if t[self.i] == ",":
                    self.i += 1
                elif t[self.i] != "}":
                    raise self.err("expected ',' or '}'")
        if c == "[":
            self.i += 1
            out = []
            while True:
                self.ws()
                if t[self.i] == "]":
                    self.i += 1
                    return out
                out.append(self.value())
                self.ws()
                if t[self.i] == ",":
                    self.i += 1
                elif t[self.i] != "]":
                    raise self.err("expected ',' or ']'")
        if c == '"':
            return self.string()
        for word, v in (("true", True), ("false", False), ("null", None)):
            if t.startswith(word, self.i):
                self.i += len(word)
                return v
        j = self.i
        while j < len(t) and t[j] in "+-0123456789.eE":
            j += 1
        if j == self.i:
            raise self.err(f"unexpected {c!r}")
        tok = t[self.i:j]
        self.i = j
        digits = tok[1:] if tok.startswith("-") else tok
        if digits.isdigit() and digits.isascii():
            return int(tok)
        return Raw(tok)

    def string(self):
        t = self.t
        self.i += 1
        out = []
        while True:
            c = t[self.i]
            if c == '"':
                self.i += 1
                return "".join(out)
            if c == "\\":
                e = t[self.i + 1]
                self.i += 2
                if e == "u":
                    cp = int(t[self.i:self.i + 4], 16)
                    self.i += 4
                    if 0xD800 <= cp < 0xDC00 and t.startswith("\\u", self.i):
                        lo = int(t[self.i + 2:self.i + 6], 16)
                        if 0xDC00 <= lo < 0xE000:
                            cp = 0x10000 + ((cp - 0xD800) << 10) + (lo - 0xDC00)
                            self.i += 6
                    out.append(chr(cp))
                else:
                    out.append({"n": "\n", "t": "\t", "r": "\r", "b": "\b", "f": "\f"}.get(e, e))
            else:
                out.append(c)
                self.i += 1


def _str(s):
    out = ['"']
    for c in s:
        if c == '"':
            out.append('\\"')
        elif c == "\\":
            out.append("\\\\")
        elif c == "\n":
            out.append("\\n")
        elif c == "\r":
            out.append("\\r")
        elif c == "\t":
            out.append("\\t")
        elif ord(c) < 0x20:
            out.append("\\u%04x" % ord(c))
        else:
            out.append(c)
    out.append('"')
    return "".join(out)


def _dump(v, ind, out):
    if v is True:
        out.append("true")
    elif v is False:
        out.append("false")
    elif v is None:
        out.append("null")
    elif isinstance(v, Raw):
        out.append(str(v))
    elif isinstance(v, int):
        out.append(str(v))
    elif isinstance(v, str):
        out.append(_str(v))
    elif isinstance(v, dict):
        if not v:
            out.append("{}")
            return
        out.append("{\n")
        pad = "    " * (ind + 1)
        for n, (k, x) in enumerate(v.items()):
            out.append(pad + _str(k) + ": ")
            _dump(x, ind + 1, out)
            out.append(",\n" if n + 1 < len(v) else "\n")
        out.append("    " * ind + "}")
    elif isinstance(v, list):
        if not v:
            out.append("[]")
            return
        out.append("[\n")
        pad = "    " * (ind + 1)
        for n, x in enumerate(v):
            out.append(pad)
            _dump(x, ind + 1, out)
            out.append(",\n" if n + 1 < len(v) else "\n")
        out.append("    " * ind + "]")
    else:
        raise TypeError(f"json: can't write {type(v).__name__}")


def dumps(v):
    out = []
    _dump(v, 0, out)
    out.append("\n")
    return "".join(out)
