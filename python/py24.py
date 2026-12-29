"""Clean-room Python 2.4 .pyc marshal loader, bytecode VM, and Scripts*.pak booter."""
import builtins as _builtins
import functools as _functools
import importlib as _importlib
import importlib.abc as _abc
import importlib.util as _util
import io as _io
import itertools as _itertools
import keyword as _keyword
import math as _math
import operator as _op
from pathlib import Path as _Path
import pickle as _pickle
import struct as _struct
import sys as _sys
import types as _types
import weakref as _weakref
import zipfile as _zipfile

_UNSET = object()
_CO_VARARGS = 0x04
_CO_VARKEYWORDS = 0x08
_CO_GENERATOR = 0x20


def loads_marshal_24(data, encoding="cp1251"):
    """Parse Python 2.4 marshaled object stream."""
    pos = 0
    n_data = len(data)
    interned = []

    def read(n):
        nonlocal pos
        if pos + n > n_data:
            raise ValueError("truncated marshal stream")
        s = data[pos : pos + n]
        pos += n
        return s

    def u8():
        return read(1)[0]

    def i32():
        return _struct.unpack("<i", read(4))[0]

    def u32():
        return _struct.unpack("<I", read(4))[0]

    def r_obj():
        t = chr(u8())
        if t in ("0", "N"):
            return None
        if t == "F":
            return False
        if t == "T":
            return True
        if t == "S":
            return StopIteration
        if t == ".":
            return Ellipsis
        if t == "i":
            return i32()
        if t == "I":
            return _struct.unpack("<q", read(8))[0]
        if t == "f":
            return float(read(u8()).decode("ascii"))
        if t == "g":
            return _struct.unpack("<d", read(8))[0]
        if t == "x":
            r = float(read(u8()).decode("ascii"))
            im = float(read(u8()).decode("ascii"))
            return complex(r, im)
        if t == "y":
            return complex(*_struct.unpack("<dd", read(16)))
        if t == "l":
            count = i32()
            neg = count < 0
            count = abs(count)
            val = 0
            for k in range(count):
                val |= _struct.unpack("<H", read(2))[0] << (15 * k)
            return -val if neg else val
        if t == "s":
            return read(u32()).decode(encoding, "replace")
        if t == "t":
            s = read(u32()).decode(encoding, "replace")
            interned.append(s)
            return s
        if t == "R":
            return interned[u32()]
        if t == "u":
            return read(u32()).decode("utf-8", "replace")
        if t == "(":
            return tuple(r_obj() for _ in range(u32()))
        if t == "[":
            return [r_obj() for _ in range(u32())]
        if t == "{":
            d = {}
            while pos < n_data and data[pos : pos + 1] != b"0":
                k = r_obj()
                v = r_obj()
                d[k] = v
            if pos < n_data:
                read(1)
            return d
        if t == "c":
            argcount = i32()
            nlocals = i32()
            stacksize = i32()
            flags = i32()
            code = r_raw()
            consts = r_obj()
            names = r_obj()
            varnames = r_obj()
            freevars = r_obj()
            cellvars = r_obj()
            filename = r_obj()
            name = r_obj()
            firstlineno = i32()
            lnotab = r_raw()
            return Py24Code(
                argcount, nlocals, stacksize, flags, code, consts, names,
                varnames, freevars, cellvars, filename, name, firstlineno, lnotab,
            )
        raise ValueError(f"unsupported Python 2.4 marshal tag: {t!r}")

    def r_raw():
        t = chr(u8())
        if t == "s":
            return read(u32())
        if t == "t":
            b = read(u32())
            interned.append(b.decode(encoding, "replace"))
            return b
        raise ValueError(f"expected raw string tag, got {t!r}")

    return r_obj()


class _Cell:
    __slots__ = ("value",)

    def __init__(self, value=_UNSET):
        self.value = value


class Py24Code:
    __slots__ = (
        "co_argcount", "co_nlocals", "co_stacksize", "co_flags", "co_code",
        "co_consts", "co_names", "co_varnames", "co_freevars", "co_cellvars",
        "co_filename", "co_name", "co_firstlineno", "co_lnotab",
    )

    def __init__(
        self, argcount, nlocals, stacksize, flags, code, consts, names,
        varnames, freevars, cellvars, filename, name, firstlineno, lnotab,
    ):
        self.co_argcount = argcount
        self.co_nlocals = nlocals
        self.co_stacksize = stacksize
        self.co_flags = flags
        self.co_code = code
        self.co_consts = consts
        self.co_names = names
        self.co_varnames = varnames
        self.co_freevars = freevars
        self.co_cellvars = cellvars
        self.co_filename = filename
        self.co_name = name
        self.co_firstlineno = firstlineno
        self.co_lnotab = lnotab


def _py2_ord(c):
    if isinstance(c, str) and len(c) == 1:
        code = ord(c)
        if code < 128:
            return code
        try:
            return c.encode("cp1251")[0]
        except UnicodeEncodeError:
            return code
    return ord(c)


def _py2_chr(n):
    if 0 <= n < 128:
        return chr(n)
    return bytes([n]).decode("cp1251", "replace")


_FRAME_STACK = []
_EVAL_CACHE = {}


def _py2_eval(expr, glb=None, loc=None):
    if glb is None and _FRAME_STACK:
        f_glb, f_loc = _FRAME_STACK[-1]
        glb = f_glb
        if loc is None:
            loc = f_loc()
    if isinstance(expr, str):
        code = _EVAL_CACHE.get(expr)
        if code is None:
            if len(_EVAL_CACHE) >= 2048:
                _EVAL_CACHE.clear()
            code = compile(expr, "<py24-eval>", "eval")
            _EVAL_CACHE[expr] = code
        expr = code
    if glb is None:
        return eval(expr)
    if loc is None:
        return eval(expr, glb)
    return eval(expr, glb, loc)


def _py2_globals():
    if _FRAME_STACK:
        return _FRAME_STACK[-1][0]
    return globals()


def _py2_locals():
    if _FRAME_STACK:
        return _FRAME_STACK[-1][1]()
    return locals()


def _py2_map(func, *iterables):
    if not iterables:
        raise TypeError("map() requires at least two args")
    if len(iterables) == 1:
        it = iterables[0]
        return list(it) if func is None else [func(x) for x in it]
    zipped = _itertools.zip_longest(*iterables, fillvalue=None)
    return list(zipped) if func is None else [func(*args) for args in zipped]


def _py2_filter(func, iterable):
    if isinstance(iterable, str):
        return "".join(c for c in iterable if (c if func is None else func(c)))
    if isinstance(iterable, tuple):
        return tuple(x for x in iterable if (x if func is None else func(x)))
    return [x for x in iterable if (x if func is None else func(x))]


def _py2_zip(*iterables):
    return list(zip(*iterables))


def _py2_range(*args):
    return list(range(*args))


_PY2_BUILTINS = {
    "ord": _py2_ord,
    "chr": _py2_chr,
    "unichr": chr,
    "eval": _py2_eval,
    "globals": _py2_globals,
    "locals": _py2_locals,
    "map": _py2_map,
    "filter": _py2_filter,
    "zip": _py2_zip,
    "range": _py2_range,
    "xrange": range,
    "unicode": str,
    "basestring": str,
    "long": int,
    "file": open,
    "buffer": memoryview,
    "StandardError": Exception,
    "apply": lambda f, a=(), kw=None: f(*a, **(kw or {})),
    "reduce": _functools.reduce,
    "intern": _sys.intern,
    "reload": _importlib.reload,
    "cmp": lambda a, b: (a > b) - (a < b),
}


def _py2_div(a, b):
    if isinstance(a, int) and not isinstance(a, bool) and isinstance(b, int) and not isinstance(b, bool):
        return a // b
    return a / b


def _py2_cmp_key(x):
    if x is None:
        return (0, "", 0)
    t = type(x)
    if t in (int, float, bool):
        return (1, "num", x)
    return (2, t.__name__, id(t))


def _py2_compare(op_id, a, b):
    if op_id == 6:
        return a in b
    if op_id == 7:
        return a not in b
    if op_id == 8:
        return a is b
    if op_id == 9:
        return a is not b
    if op_id == 10:
        if isinstance(b, tuple):
            return any(_py2_compare(10, a, item) for item in b)
        if isinstance(b, type) and issubclass(b, BaseException):
            return isinstance(a, b) or (isinstance(a, type) and issubclass(a, b))
        return a == b
    if op_id == 2:
        return a == b
    if op_id == 3:
        return a != b
    try:
        if op_id == 0:
            return a < b
        if op_id == 1:
            return a <= b
        if op_id == 4:
            return a > b
        if op_id == 5:
            return a >= b
    except TypeError:
        ka, kb = _py2_cmp_key(a), _py2_cmp_key(b)
        if op_id == 0:
            return ka < kb
        if op_id == 1:
            return ka <= kb
        if op_id == 4:
            return ka > kb
        if op_id == 5:
            return ka >= kb
    raise ValueError(f"unknown compare op {op_id}")


def _py2_slice(obj, start, stop):
    return obj[start:stop]


def _py2_store_slice(obj, start, stop, val):
    obj[start:stop] = val


def _py2_del_slice(obj, start, stop):
    del obj[start:stop]


def _py2_cmp_vals(a, b):
    try:
        if a == b:
            return 0
        return -1 if a < b else 1
    except TypeError:
        ka, kb = _py2_cmp_key(a), _py2_cmp_key(b)
        return (ka > kb) - (ka < kb)


def _py2_list_sort(lst):
    import functools as _ft

    def sort(cmp=None, key=None, reverse=False):
        if cmp is not None:
            lst.sort(key=_ft.cmp_to_key(cmp), reverse=reverse)
            return
        try:
            lst.sort(key=key, reverse=reverse)
        except TypeError:
            if key is None:
                lst.sort(key=_ft.cmp_to_key(_py2_cmp_vals), reverse=reverse)
            else:
                lst.sort(key=lambda x: _ft.cmp_to_key(_py2_cmp_vals)(key(x)), reverse=reverse)

    return sort


def _py2_dict_attr(d, name):
    if name in ("keys", "values", "items"):
        if getattr(type(d), name, None) is getattr(dict, name, None):
            return lambda: list(getattr(d, name)())
        return getattr(d, name)
    if hasattr(d, name):
        return getattr(d, name)
    if name == "has_key":
        return lambda k: k in d
    if name == "iterkeys":
        return lambda: iter(d.keys())
    if name == "iteritems":
        return lambda: iter(d.items())
    if name == "itervalues":
        return lambda: iter(d.values())
    return None


def _py2_import(name, globals_ns, locals_ns, fromlist):
    pkg = globals_ns.get("__package__")
    mod_name = globals_ns.get("__name__", "")
    if not pkg and mod_name:
        if "__path__" in globals_ns:
            pkg = mod_name
        elif "." in mod_name:
            pkg = mod_name.rsplit(".", 1)[0]
    if pkg:
        candidate = f"{pkg}.{name}"
        try:
            __import__(candidate, globals_ns, locals_ns, fromlist or (), 0)
            if not fromlist and "." in name:
                return _sys.modules[f"{pkg}.{name.split('.', 1)[0]}"]
            return _sys.modules[candidate]
        except ImportError as exc:
            if candidate not in _sys.modules:
                pass
    mod = __import__(name, globals_ns, locals_ns, fromlist or (), 0)
    if fromlist and "." in name:
        return _sys.modules[name]
    return mod


def _py2_build_class(name, bases, namespace):
    bases = tuple(bases)
    # Python 2 permits an explicit object alongside a classic mixin.
    # All VM classes already inherit object under Python 3.
    if len(bases) > 1 and bases.count(object) == 1:
        bases = tuple(base for base in bases if base is not object)
    if not bases:
        bases = (object,)
    attrs = dict(namespace)
    if "__nonzero__" in attrs:
        # Python 2 accepts bool or int. Special methods must be on the class.
        def truth(obj):
            value = obj.__nonzero__()
            if not isinstance(value, int):
                raise TypeError("__nonzero__ should return bool or int")
            return bool(value)
        attrs["__bool__"] = truth
    return type(name, bases, attrs)


_UNARY = {
    10: _op.pos,
    11: _op.neg,
    12: _op.not_,
    13: repr,
    15: _op.invert,
}
_BINARY = {
    19: _op.pow,
    20: _op.mul,
    21: _py2_div,
    22: _op.mod,
    23: _op.add,
    24: _op.sub,
    25: _op.getitem,
    26: _op.floordiv,
    27: _op.truediv,
    62: _op.lshift,
    63: _op.rshift,
    64: _op.and_,
    65: _op.xor,
    66: _op.or_,
}
_INPLACE = {
    28: _op.ifloordiv,
    29: _op.itruediv,
    55: _op.iadd,
    56: _op.isub,
    57: _op.imul,
    58: _py2_div,
    59: _op.imod,
    67: _op.ipow,
    75: _op.ilshift,
    76: _op.irshift,
    77: _op.iand,
    78: _op.ixor,
    79: _op.ior,
}


def _exec_code(code, globals_ns, locals_ns, fast_locals=None, cells=None, is_gen=False, needs_frame=True):
    bc = code.co_code
    consts = code.co_consts
    names = code.co_names
    varnames = code.co_varnames
    cell_names = code.co_cellvars + code.co_freevars
    n_data = len(bc)
    ip = 0
    stack = []
    blocks = []
    exc_info = (None, None, None)

    if fast_locals is None:
        fast_locals = [_UNSET] * len(varnames)
    if cells is None:
        cells = [_Cell() for _ in cell_names]

    def _get_locals():
        if not varnames:
            return locals_ns
        d = dict(locals_ns)
        for i, nm in enumerate(varnames):
            v = fast_locals[i]
            if v is not _UNSET:
                d[nm] = v
        return d

    frame_entry = (globals_ns, _get_locals)

    def run():
        if needs_frame:
            _FRAME_STACK.append(frame_entry)
        try:
            return (yield from _run_inner())
        finally:
            if needs_frame and _FRAME_STACK and _FRAME_STACK[-1] is frame_entry:
                _FRAME_STACK.pop()

    def _run_inner():
        nonlocal ip, exc_info

        def _unwind_return(val):
            nonlocal ip
            for idx in range(len(blocks) - 1, -1, -1):
                if blocks[idx][0] == 122:
                    _, target, height = blocks[idx]
                    del blocks[idx:]
                    del stack[height:]
                    stack.append(("__RETURN__", val))
                    ip = target
                    return False
            return True

        def _unwind_break():
            nonlocal ip
            while blocks:
                kind, target, height = blocks.pop()
                del stack[height:]
                if kind == 122:
                    stack.append(("__BREAK__", None))
                    ip = target
                    return
                if kind == 120:
                    ip = target
                    return

        def _unwind_continue(target):
            nonlocal ip
            for idx in range(len(blocks) - 1, -1, -1):
                kind, btarget, height = blocks[idx]
                if kind == 122:
                    del blocks[idx:]
                    del stack[height:]
                    stack.append(("__CONTINUE__", target))
                    ip = btarget
                    return
                if kind == 120:
                    break
            ip = target

        while ip < n_data:
            try:
                op = bc[ip]
                ip += 1
                arg = 0
                if op >= 90:
                    arg = bc[ip] | (bc[ip + 1] << 8)
                    ip += 2
                    while op == 143:  # EXTENDED_ARG
                        op = bc[ip]
                        ip += 1
                        arg = (arg << 16) | bc[ip] | (bc[ip + 1] << 8)
                        ip += 2

                if op == 124:  # LOAD_FAST
                    val = fast_locals[arg]
                    if val is _UNSET:
                        raise UnboundLocalError(f"local variable {varnames[arg]!r} referenced before assignment")
                    stack.append(val)
                elif op == 105:  # LOAD_ATTR
                    stack[-1] = _load_attr(stack[-1], names[arg])
                elif op == 100:  # LOAD_CONST
                    stack.append(consts[arg])
                elif op == 131 and arg < 256:
                    if arg:
                        pos = stack[-arg:]
                        del stack[-arg:]
                        stack.append(stack.pop()(*pos))
                        del pos
                    else:
                        stack.append(stack.pop()())
                elif op == 116:  # LOAD_GLOBAL
                    stack.append(_load_global(globals_ns, names[arg]))
                elif op == 125:  # STORE_FAST
                    fast_locals[arg] = stack.pop()
                elif op == 83:  # RETURN_VALUE
                    val = stack.pop()
                    if _unwind_return(val):
                        if is_gen:
                            return
                        return val
                elif op == 0:  # STOP_CODE
                    break
                elif op == 111:  # JUMP_IF_FALSE (does NOT pop in Py2.4!)
                    if not stack[-1]:
                        ip += arg
                elif op == 95:  # STORE_ATTR
                    obj = stack.pop()
                    setattr(obj, names[arg], stack.pop())
                elif op == 106:  # COMPARE_OP
                    b = stack.pop()
                    stack[-1] = _py2_compare(arg, stack[-1], b)
                elif op == 9:  # NOP
                    continue
                elif op == 1:  # POP_TOP
                    stack.pop()
                elif op == 2:  # ROT_TWO
                    stack[-1], stack[-2] = stack[-2], stack[-1]
                elif op == 3:  # ROT_THREE
                    stack[-1], stack[-2], stack[-3] = stack[-2], stack[-3], stack[-1]
                elif op == 4:  # DUP_TOP
                    stack.append(stack[-1])
                elif op == 5:  # ROT_FOUR
                    stack[-1], stack[-2], stack[-3], stack[-4] = (
                        stack[-2], stack[-3], stack[-4], stack[-1]
                    )
                elif op == 99:  # DUP_TOPX
                    stack.extend(stack[-arg:])
                elif op in _UNARY:
                    stack[-1] = _UNARY[op](stack[-1])
                elif op in _BINARY:
                    b = stack.pop()
                    stack[-1] = _BINARY[op](stack[-1], b)
                elif op in _INPLACE:
                    b = stack.pop()
                    stack[-1] = _INPLACE[op](stack[-1], b)
                elif op == 18:  # LIST_APPEND (Py2.4 pops val and list)
                    val = stack.pop()
                    lst = stack.pop()
                    lst.append(val)
                elif 30 <= op <= 33:  # SLICE+0..3
                    off = op - 30
                    stop = stack.pop() if (off & 2) else None
                    start = stack.pop() if (off & 1) else None
                    stack[-1] = _py2_slice(stack[-1], start, stop)
                elif 40 <= op <= 43:  # STORE_SLICE+0..3
                    off = op - 40
                    stop = stack.pop() if (off & 2) else None
                    start = stack.pop() if (off & 1) else None
                    obj = stack.pop()
                    val = stack.pop()
                    _py2_store_slice(obj, start, stop, val)
                elif 50 <= op <= 53:  # DELETE_SLICE+0..3
                    off = op - 50
                    stop = stack.pop() if (off & 2) else None
                    start = stack.pop() if (off & 1) else None
                    obj = stack.pop()
                    _py2_del_slice(obj, start, stop)
                elif op == 60:  # STORE_SUBSCR
                    key = stack.pop()
                    obj = stack.pop()
                    obj[key] = stack.pop()
                elif op == 61:  # DELETE_SUBSCR
                    key = stack.pop()
                    obj = stack.pop()
                    del obj[key]
                elif op == 68:  # GET_ITER
                    stack[-1] = iter(stack[-1])
                elif op == 70:  # PRINT_EXPR
                    val = stack.pop()
                    if val is not None:
                        print(repr(val), file=_sys.stdout)
                elif op == 71:  # PRINT_ITEM
                    print(stack.pop(), end=" ", file=_sys.stdout)
                elif op == 72:  # PRINT_NEWLINE
                    print(file=_sys.stdout)
                elif op == 73:  # PRINT_ITEM_TO
                    stream = stack.pop()
                    val = stack.pop()
                    print(val, end=" ", file=_sys.stdout if stream is None else stream)
                elif op == 74:  # PRINT_NEWLINE_TO
                    stream = stack.pop()
                    print(file=_sys.stdout if stream is None else stream)
                elif op == 80:  # BREAK_LOOP
                    _unwind_break()
                elif op == 82:  # LOAD_LOCALS
                    stack.append(locals_ns)
                elif op == 84:  # IMPORT_STAR
                    mod = stack.pop()
                    public = getattr(mod, "__all__", None)
                    if public is None:
                        public = [k for k in dir(mod) if not k.startswith("_")]
                    for k in public:
                        locals_ns[k] = getattr(mod, k)
                elif op == 85:  # EXEC_STMT
                    loc = stack.pop()
                    glb = stack.pop()
                    stmt = stack.pop()
                    if glb is None:
                        glb = globals_ns
                        if loc is None:
                            loc = locals_ns
                    elif loc is None:
                        loc = glb
                    if getattr(stmt, "name", None) and _Path(stmt.name).name.lower() == "config.info":
                        # Lib.configure passes the open configuration file to EXEC_STMT.
                        loc.update(_config_values(_Path(stmt.name)))
                    elif isinstance(stmt, Py24Code):
                        _exec_code(stmt, glb, loc)
                    else:
                        exec(stmt, glb, loc)
                elif op == 86:  # YIELD_VALUE
                    val = stack.pop()
                    if _FRAME_STACK and _FRAME_STACK[-1] is frame_entry:
                        _FRAME_STACK.pop()
                    yield val
                    _FRAME_STACK.append(frame_entry)
                elif op == 87:  # POP_BLOCK
                    blocks.pop()
                elif op == 88:  # END_FINALLY
                    top = stack.pop()
                    if top is None:
                        continue
                    if isinstance(top, tuple) and len(top) == 2:
                        tag, payload = top
                        if tag == "__RETURN__":
                            if _unwind_return(payload):
                                if is_gen:
                                    return
                                return payload
                            continue
                        if tag == "__BREAK__":
                            _unwind_break()
                            continue
                        if tag == "__CONTINUE__":
                            _unwind_continue(payload)
                            continue
                    if isinstance(top, type) and issubclass(top, BaseException):
                        val = stack.pop()
                        tb = stack.pop()
                        raise val.with_traceback(tb) if isinstance(val, BaseException) else top(val)
                    if isinstance(top, BaseException):
                        stack.pop()
                        stack.pop()
                        raise top
                elif op == 89:  # BUILD_CLASS
                    ns = stack.pop()
                    bases = stack.pop()
                    cls_name = stack.pop()
                    stack.append(_py2_build_class(cls_name, bases, ns))
                elif op == 90:  # STORE_NAME
                    locals_ns[names[arg]] = stack.pop()
                elif op == 91:  # DELETE_NAME
                    locals_ns.pop(names[arg], None)
                elif op == 92:  # UNPACK_SEQUENCE
                    items = list(stack.pop())
                    if len(items) != arg:
                        raise ValueError(f"expected {arg} values to unpack, got {len(items)}")
                    stack.extend(reversed(items))
                elif op == 93:  # FOR_ITER
                    try:
                        stack.append(next(stack[-1]))
                    except StopIteration:
                        stack.pop()
                        ip += arg
                elif op == 96:  # DELETE_ATTR
                    delattr(stack.pop(), names[arg])
                elif op == 97:  # STORE_GLOBAL
                    globals_ns[names[arg]] = stack.pop()
                elif op == 98:  # DELETE_GLOBAL
                    globals_ns.pop(names[arg], None)
                elif op == 101:  # LOAD_NAME
                    nm = names[arg]
                    if nm in locals_ns:
                        stack.append(locals_ns[nm])
                    elif nm in globals_ns:
                        stack.append(globals_ns[nm])
                    elif nm in _PY2_BUILTINS:
                        stack.append(_PY2_BUILTINS[nm])
                    elif hasattr(_builtins, nm):
                        stack.append(getattr(_builtins, nm))
                    else:
                        raise NameError(f"name {nm!r} is not defined")
                elif op == 102:  # BUILD_TUPLE
                    if arg:
                        stack[-arg:] = [tuple(stack[-arg:])]
                    else:
                        stack.append(())
                elif op == 103:  # BUILD_LIST
                    if arg:
                        stack[-arg:] = [stack[-arg:]]
                    else:
                        stack.append([])
                elif op == 104:  # BUILD_MAP
                    stack.append({})
                elif op == 107:  # IMPORT_NAME
                    fromlist = stack.pop()
                    stack.append(_py2_import(names[arg], globals_ns, locals_ns, fromlist))
                elif op == 108:  # IMPORT_FROM
                    nm = names[arg]
                    mod = stack[-1]
                    if not hasattr(mod, nm):
                        sub = f"{mod.__name__}.{nm}"
                        try:
                            __import__(sub)
                            stack.append(_sys.modules[sub])
                            continue
                        except ImportError:
                            pass
                    stack.append(getattr(mod, nm))
                elif op == 110:  # JUMP_FORWARD
                    ip += arg
                elif op == 112:  # JUMP_IF_TRUE (does NOT pop in Py2.4!)
                    if stack[-1]:
                        ip += arg
                elif op == 113:  # JUMP_ABSOLUTE
                    ip = arg
                elif op == 119:  # CONTINUE_LOOP
                    _unwind_continue(arg)
                elif op in (120, 121, 122):  # SETUP_LOOP / SETUP_EXCEPT / SETUP_FINALLY
                    blocks.append((op, ip + arg, len(stack)))
                elif op == 126:  # DELETE_FAST
                    fast_locals[arg] = _UNSET
                elif op == 130:  # RAISE_VARARGS
                    if arg == 0:
                        if exc_info[1] is not None:
                            raise exc_info[1]
                        raise RuntimeError("No active exception to reraise")
                    if arg == 1:
                        exc = stack.pop()
                        raise exc() if isinstance(exc, type) and issubclass(exc, BaseException) else (
                            exc if isinstance(exc, BaseException) else RuntimeError(str(exc))
                        )
                    if arg == 2:
                        val = stack.pop()
                        typ = stack.pop()
                        if isinstance(typ, type) and issubclass(typ, BaseException):
                            raise typ(val) if not isinstance(val, typ) else val
                        raise RuntimeError(f"{typ}: {val}")
                    tb = stack.pop()
                    val = stack.pop()
                    typ = stack.pop()
                    exc = typ(val) if isinstance(typ, type) and not isinstance(val, typ) else val
                    raise exc.with_traceback(tb)
                elif op in (131, 140, 141, 142):  # CALL_FUNCTION*
                    kw_dict = dict(stack.pop()) if op in (141, 142) else {}
                    var_args = tuple(stack.pop()) if op in (140, 142) else ()
                    n_pos = arg & 0xFF
                    n_kw = (arg >> 8) & 0xFF
                    kw = {}
                    for _ in range(n_kw):
                        v = stack.pop()
                        k = stack.pop()
                        kw[k] = v
                    kw.update(kw_dict)
                    pos = [stack.pop() for _ in range(n_pos)]
                    pos.reverse()
                    func = stack.pop()
                    stack.append(func(*pos, *var_args, **kw))
                elif op == 132:  # MAKE_FUNCTION
                    fn_code = stack.pop()
                    defaults = tuple(stack.pop() for _ in range(arg))[::-1]
                    stack.append(Py24Function(fn_code, globals_ns, defaults, ()))
                elif op == 133:  # BUILD_SLICE
                    if arg == 3:
                        step = stack.pop()
                        stop = stack.pop()
                        start = stack.pop()
                        stack.append(slice(start, stop, step))
                    else:
                        stop = stack.pop()
                        start = stack.pop()
                        stack.append(slice(start, stop))
                elif op == 134:  # MAKE_CLOSURE (Py2.4 pops freevar cells directly, then defaults)
                    fn_code = stack.pop()
                    n_free = len(fn_code.co_freevars)
                    if n_free:
                        closure = tuple(stack[-n_free:])
                        del stack[-n_free:]
                    else:
                        closure = ()
                    defaults = tuple(stack.pop() for _ in range(arg))[::-1]
                    stack.append(Py24Function(fn_code, globals_ns, defaults, closure))
                elif op == 135:  # LOAD_CLOSURE
                    stack.append(cells[arg])
                elif op == 136:  # LOAD_DEREF
                    val = cells[arg].value
                    if val is _UNSET:
                        raise NameError(f"free variable {cell_names[arg]!r} referenced before assignment")
                    stack.append(val)
                elif op == 137:  # STORE_DEREF
                    cells[arg].value = stack.pop()
                else:
                    raise NotImplementedError(f"unsupported Python 2.4 opcode {op} in {code.co_filename}:{code.co_name}")
            except BaseException as exc:
                handled = False
                while blocks:
                    kind, target, height = blocks.pop()
                    if kind == 120:
                        continue
                    del stack[height:]
                    exc_info = (type(exc), exc, exc.__traceback__)
                    stack.append(exc.__traceback__)
                    stack.append(exc)
                    stack.append(type(exc))
                    ip = target
                    handled = True
                    break
                if not handled:
                    raise
        return None

    if is_gen:
        return run()
    gen = run()
    try:
        next(gen)
    except StopIteration as stop:
        return stop.value
    return None


def _load_global(ns, name):
    if name in ns:
        return ns[name]
    if name in _PY2_BUILTINS:
        return _PY2_BUILTINS[name]
    try:
        return getattr(_builtins, name)
    except AttributeError:
        raise NameError(f"global name {name!r} is not defined") from None


_PY2_DICT_ATTRS = frozenset(("has_key", "iterkeys", "iteritems", "itervalues", "keys", "values", "items"))


def _load_attr(obj, name):
    if name in _PY2_DICT_ATTRS and isinstance(obj, dict):
        return _py2_dict_attr(obj, name)
    if name == "sort" and isinstance(obj, list):
        return _py2_list_sort(obj)
    return getattr(obj, name)


def _unpack(items, count):
    values = list(items)
    if len(values) != count:
        raise ValueError(f"expected {count} values to unpack, got {len(values)}")
    return reversed(values)


def _raise_varargs(argc, vals):
    if argc == 0:
        raise RuntimeError("No active exception to reraise")
    if argc == 1:
        exc = vals[0]
        if isinstance(exc, type) and issubclass(exc, BaseException):
            raise exc()
        raise exc if isinstance(exc, BaseException) else RuntimeError(str(exc))
    if argc == 2:
        typ, val = vals
        if isinstance(typ, type) and issubclass(typ, BaseException):
            raise typ(val) if not isinstance(val, typ) else val
        raise RuntimeError(f"{typ}: {val}")
    typ, val, tb = vals
    if isinstance(typ, type) and issubclass(typ, BaseException):
        exc = typ(val) if not isinstance(val, typ) else val
        raise exc.with_traceback(tb)
    raise RuntimeError(f"{typ}: {val}")


def _py2_import_from(mod, nm):
    if not hasattr(mod, nm):
        sub = f"{mod.__name__}.{nm}"
        try:
            __import__(sub)
            return _sys.modules[sub]
        except ImportError:
            pass
    return getattr(mod, nm)


def _lit_expr(val, fallback):
    if val is None or isinstance(val, bool):
        return repr(val)
    if isinstance(val, int) and -1_000_000_000 <= val <= 1_000_000_000:
        return repr(val)
    if isinstance(val, float) and _math.isfinite(val):
        return repr(val)
    if isinstance(val, str) and len(val) <= 64 and "\0" not in val:
        return repr(val)
    return fallback


def _is_direct_attr(aname):
    return (
        aname not in _PY2_DICT_ATTRS
        and aname != "sort"
        and aname.isidentifier()
        and not _keyword.iskeyword(aname)
    )


def _compile_hot_regs(code, globals_ns, closure):
    """Register-based Py2.4 compiler using CPython locals and direct .attr caches."""
    bc = code.co_code
    if not 0 < len(bc) <= 4096 or code.co_cellvars:
        return None
    if any(k in code.co_names for k in ("eval", "locals", "globals")):
        return None
    n_pos = code.co_argcount
    n_locals = len(code.co_varnames)
    consts = code.co_consts
    names = code.co_names
    instrs = []
    targets = {0}
    has_loop = False
    ip = 0
    while ip < len(bc):
        start = ip
        op = bc[ip]
        ip += 1
        arg = 0
        if op >= 90:
            if ip + 2 > len(bc):
                return None
            arg = bc[ip] | (bc[ip + 1] << 8)
            ip += 2
        if op == 120:
            target = ip + arg
            targets.update((target, ip))
            has_loop = True
        elif op == 93:
            target = ip + arg
            targets.update((target, ip))
            has_loop = True
        elif op in (110, 111, 112):
            target = ip + arg
            targets.update((target, ip))
        elif op == 113:
            if arg <= start:
                has_loop = True
            targets.update((arg, ip))
        elif op == 119:
            has_loop = True
            targets.add(arg)
        instrs.append((start, op, arg, ip))

    # Static stack-depth inference; reject on inconsistent merge depth or unsupported op.
    idx_by_off = {start: i for i, (start, _, _, _) in enumerate(instrs)}
    entry_depth = {}
    break_targets = {}
    max_depth = 0
    work = [(0, 0, ())]
    op_table_simple = (
        1, 2, 3, 4, 5, 9, 18, 19, 20, 21, 23, 24, 25, 26, 27, 30, 31, 32, 33,
        60, 61, 68, 80, 83, 87, 92, 93, 95, 97, 99, 100, 102, 103, 104, 105,
        106, 107, 108, 110, 111, 112, 113, 119, 120, 124, 125, 126, 130, 131,
        132, 133, 136, 140, 141, 142,
    )
    valid_ops = frozenset(op_table_simple) | frozenset(_UNARY) | frozenset(_BINARY) | frozenset(_INPLACE)
    instr_depth = {}
    while work:
        i, d, lstack = work.pop()
        if i >= len(instrs) or d < 0 or d > 128:
            return None
        start, op, arg, nxt_ip = instrs[i]
        if op not in valid_ops:
            return None
        prev_d = instr_depth.get(start)
        if prev_d is not None:
            if prev_d != d:
                return None
            continue
        instr_depth[start] = d
        if start in targets:
            entry_depth[start] = d
        if d > max_depth:
            max_depth = d
        if op == 83 or op == 130:
            if d < 1 and op == 83:
                return None
            continue
        if op == 120:
            work.append((i + 1, d, lstack + ((nxt_ip + arg, d),)))
            continue
        if op == 87:
            if not lstack:
                return None
            work.append((i + 1, d, lstack[:-1]))
            continue
        if op == 80:
            if not lstack:
                return None
            btgt, bd = lstack[-1]
            bi = idx_by_off.get(btgt)
            if bi is None:
                return None
            prev_bt = break_targets.get(start)
            if prev_bt is not None and prev_bt != btgt:
                return None
            break_targets[start] = btgt
            work.append((bi, bd, lstack[:-1]))
            continue
        if op == 119:
            bi = idx_by_off.get(arg)
            if bi is None:
                return None
            work.append((bi, d, lstack))
            continue
        if op in (110, 113):
            tgt = (nxt_ip + arg) if op == 110 else arg
            bi = idx_by_off.get(tgt)
            if bi is None:
                return None
            work.append((bi, d, lstack))
            continue
        if op in (111, 112):
            if d < 1:
                return None
            tgt = nxt_ip + arg
            bi = idx_by_off.get(tgt)
            if bi is None:
                return None
            work.append((bi, d, lstack))
            work.append((i + 1, d, lstack))
            continue
        if op == 93:
            if d < 1:
                return None
            bi = idx_by_off.get(nxt_ip + arg)
            if bi is None:
                return None
            work.append((bi, d - 1, lstack))
            if d + 1 > max_depth:
                max_depth = d + 1
            work.append((i + 1, d + 1, lstack))
            continue
        if op in (124, 136, 100, 116, 104, 108):
            nd = d + (0 if op == 108 else 1)
            if op == 108:
                if d < 1:
                    return None
                nd = d + 1
        elif op in (125, 97, 1):
            if d < 1:
                return None
            nd = d - 1
        elif op == 126 or op == 9 or op == 68:
            if op == 68 and d < 1:
                return None
            nd = d
        elif op == 4:
            if d < 1:
                return None
            nd = d + 1
        elif op == 2:
            if d < 2:
                return None
            nd = d
        elif op == 3:
            if d < 3:
                return None
            nd = d
        elif op == 5:
            if d < 4:
                return None
            nd = d
        elif op == 99:
            if d < arg or arg == 0:
                return None
            nd = d + arg
        elif op == 92:
            if d < 1:
                return None
            nd = d - 1 + arg
        elif op == 105 or op == 107:
            if d < 1:
                return None
            nd = d
        elif op == 95 or op == 61 or op == 18:
            if d < 2:
                return None
            nd = d - 2
        elif op == 60:
            if d < 3:
                return None
            nd = d - 3
        elif op in (102, 103):
            if d < arg:
                return None
            nd = d - arg + 1
        elif op == 133:
            if arg not in (2, 3) or d < arg:
                return None
            nd = d - arg + 1
        elif 30 <= op <= 33:
            off = op - 30
            pops = 1 + (off & 1) + ((off >> 1) & 1)
            if d < pops:
                return None
            nd = d - pops + 1
        elif op in _UNARY:
            if d < 1:
                return None
            nd = d
        elif op in (20, 23, 24, 25, 106) or op in _BINARY or op in _INPLACE:
            if d < 2:
                return None
            nd = d - 1
        elif op in (131, 140, 141, 142):
            np_ = arg & 0xFF
            nk_ = (arg >> 8) & 0xFF
            if np_ > 16 or nk_ > 16:
                return None
            extra = {131: 0, 140: 1, 141: 1, 142: 2}[op]
            pops = 1 + np_ + 2 * nk_ + extra
            if d < pops:
                return None
            nd = d - pops + 1
        elif op == 132:
            if d < 1 + arg:
                return None
            nd = d - arg
        else:
            return None
        if nd > max_depth:
            max_depth = nd
        work.append((i + 1, nd, lstack))

    if not instr_depth:
        return None

    # Emit basic blocks with direct local registers r0..r{max_depth-1}
    bblocks = []
    cur_off = None
    cur_lines = []
    for start, op, arg, nxt_ip in instrs:
        d = instr_depth.get(start)
        if d is None:
            continue
        if cur_off is None or start in targets:
            if cur_off is not None:
                last = cur_lines[-1] if cur_lines else ""
                if not last.startswith(("pc = ", "return ", "else: pc = ")):
                    cur_lines.append(f"pc = {start}; continue" if has_loop else f"pc = {start}")
                bblocks.append((cur_off, cur_lines))
            cur_off = start
            cur_lines = []
        if op == 124:
            if arg < n_pos:
                cur_lines.append(f"r{d} = v{arg}")
            else:
                cur_lines.append(f"r{d} = v{arg} if v{arg} is not _UNSET else _ub(names_local[{arg}])")
        elif op == 125:
            cur_lines.append(f"v{arg} = r{d - 1}")
        elif op == 126:
            cur_lines.append(f"v{arg} = _UNSET")
        elif op == 136:
            cur_lines.append(f"r{d} = freevars[{arg}].value")
        elif op == 100:
            cur_lines.append(f"r{d} = {_lit_expr(consts[arg], f'consts[{arg}]')}")
        elif op == 105:
            aname = names[arg]
            if _is_direct_attr(aname):
                cur_lines.append(f"r{d - 1} = r{d - 1}.{aname}")
            elif aname in _PY2_DICT_ATTRS or aname == "sort":
                cur_lines.append(f"r{d - 1} = _la(r{d - 1}, names[{arg}])")
            else:
                cur_lines.append(f"r{d - 1} = _ga(r{d - 1}, names[{arg}])")
        elif op == 95:
            aname = names[arg]
            if _is_direct_attr(aname):
                cur_lines.append(f"r{d - 1}.{aname} = r{d - 2}")
            else:
                cur_lines.append(f"_sa(r{d - 1}, names[{arg}], r{d - 2})")
        elif op == 116:
            gname = names[arg]
            glit = _lit_expr(gname, f"names[{arg}]")
            cur_lines.append(f"_gv = ns_get({glit}, _UNSET); r{d} = _gv if _gv is not _UNSET else _lg(ns, {glit})")
        elif op == 97:
            cur_lines.append(f"ns[names[{arg}]] = r{d - 1}")
        elif op == 107:
            cur_lines.append(f"r{d - 1} = _imp(names[{arg}], ns, {{}}, r{d - 1})")
        elif op == 108:
            cur_lines.append(f"r{d} = _imp_from(r{d - 1}, names[{arg}])")
        elif op == 131:
            np_ = arg & 0xFF
            nk_ = (arg >> 8) & 0xFF
            base = d - 1 - np_ - 2 * nk_
            pos_args = [f"r{base + 1 + j}" for j in range(np_)]
            kw_args = []
            for j in range(nk_):
                k_reg = f"r{base + 1 + np_ + 2 * j}"
                v_reg = f"r{base + 1 + np_ + 2 * j + 1}"
                kw_args.append(f"{k_reg}: {v_reg}")
            if nk_ == 0:
                cur_lines.append(f"r{base} = r{base}({', '.join(pos_args)})")
            else:
                kw_lit = "{" + ", ".join(kw_args) + "}"
                if pos_args:
                    cur_lines.append(f"r{base} = r{base}({', '.join(pos_args)}, **{kw_lit})")
                else:
                    cur_lines.append(f"r{base} = r{base}(**{kw_lit})")
        elif op in (140, 141, 142):
            np_ = arg & 0xFF
            nk_ = (arg >> 8) & 0xFF
            extra = {140: 1, 141: 1, 142: 2}[op]
            base = d - 1 - np_ - 2 * nk_ - extra
            pos_parts = [f"r{base + 1 + j}" for j in range(np_)]
            if op in (140, 142):
                var_idx = d - 2 if op == 142 else d - 1
                pos_parts.append(f"*r{var_idx}")
            kw_parts = []
            if nk_:
                for j in range(nk_):
                    k_reg = f"r{base + 1 + np_ + 2 * j}"
                    v_reg = f"r{base + 1 + np_ + 2 * j + 1}"
                    kw_parts.append(f"{k_reg}: {v_reg}")
            if op in (141, 142):
                kw_expr = f"**dict(r{d - 1})"
                if kw_parts:
                    kw_expr = f"**{{ {', '.join(kw_parts)}, **dict(r{d - 1}) }}"
            elif kw_parts:
                kw_expr = f"**{{{', '.join(kw_parts)}}}"
            else:
                kw_expr = ""
            all_parts = pos_parts + ([kw_expr] if kw_expr else [])
            cur_lines.append(f"r{base} = r{base}({', '.join(all_parts)})")
        elif op == 132:
            fn_reg = f"r{d - 1}"
            defs = ", ".join(f"r{d - 1 - arg + j}" for j in range(arg))
            def_expr = f"({defs}{',' if arg == 1 else ''})" if arg else "()"
            cur_lines.append(f"r{d - 1 - arg} = _Py24Fn({fn_reg}, ns, {def_expr}, ())")
        elif op == 130:
            if arg == 0:
                cur_lines.append("_rv(0, ())")
            else:
                vals = ", ".join(f"r{d - arg + j}" for j in range(arg))
                cur_lines.append(f"_rv({arg}, ({vals}{',' if arg == 1 else ''}))")
        elif op == 83:
            cur_lines.append(f"return r{d - 1}")
        elif op in (9, 1, 87):
            cur_lines.append("pass")
        elif op == 2:
            cur_lines.append(f"r{d - 1}, r{d - 2} = r{d - 2}, r{d - 1}")
        elif op == 3:
            cur_lines.append(f"r{d - 1}, r{d - 2}, r{d - 3} = r{d - 2}, r{d - 3}, r{d - 1}")
        elif op == 5:
            cur_lines.append(f"r{d - 1}, r{d - 2}, r{d - 3}, r{d - 4} = r{d - 2}, r{d - 3}, r{d - 4}, r{d - 1}")
        elif op == 4:
            cur_lines.append(f"r{d} = r{d - 1}")
        elif op == 99:
            cur_lines.append("; ".join(f"r{d + j} = r{d - arg + j}" for j in range(arg)))
        elif op == 92:
            lhs = ", ".join(f"r{d - 1 + arg - 1 - j}" for j in range(arg))
            cur_lines.append(f"{lhs} = _unpack_fwd(r{d - 1}, {arg})")
        elif op == 102:
            if arg == 0:
                cur_lines.append(f"r{d} = ()")
            else:
                elems = ", ".join(f"r{d - arg + j}" for j in range(arg))
                cur_lines.append(f"r{d - arg} = ({elems}{',' if arg == 1 else ''})")
        elif op == 103:
            if arg == 0:
                cur_lines.append(f"r{d} = []")
            else:
                elems = ", ".join(f"r{d - arg + j}" for j in range(arg))
                cur_lines.append(f"r{d - arg} = [{elems}]")
        elif op == 104:
            cur_lines.append(f"r{d} = {{}}")
        elif op == 18:
            cur_lines.append(f"r{d - 2}.append(r{d - 1})")
        elif op == 133:
            if arg == 2:
                cur_lines.append(f"r{d - 2} = slice(r{d - 2}, r{d - 1})")
            else:
                cur_lines.append(f"r{d - 3} = slice(r{d - 3}, r{d - 2}, r{d - 1})")
        elif op == 60:
            cur_lines.append(f"r{d - 2}[r{d - 1}] = r{d - 3}")
        elif op == 61:
            cur_lines.append(f"del r{d - 2}[r{d - 1}]")
        elif 30 <= op <= 33:
            off = op - 30
            if off == 0:
                cur_lines.append(f"r{d - 1} = _sl(r{d - 1}, None, None)")
            elif off == 1:
                cur_lines.append(f"r{d - 2} = _sl(r{d - 2}, r{d - 1}, None)")
            elif off == 2:
                cur_lines.append(f"r{d - 2} = _sl(r{d - 2}, None, r{d - 1})")
            else:
                cur_lines.append(f"r{d - 3} = _sl(r{d - 3}, r{d - 2}, r{d - 1})")
        elif op in _UNARY:
            cur_lines.append(f"r{d - 1} = _UNARY[{op}](r{d - 1})")
        elif op == 25:
            cur_lines.append(f"r{d - 2} = r{d - 2}[r{d - 1}]")
        elif op == 23:
            cur_lines.append(f"r{d - 2} = r{d - 2} + r{d - 1}")
        elif op == 24:
            cur_lines.append(f"r{d - 2} = r{d - 2} - r{d - 1}")
        elif op == 20:
            cur_lines.append(f"r{d - 2} = r{d - 2} * r{d - 1}")
        elif op in _BINARY:
            cur_lines.append(f"r{d - 2} = _BINARY[{op}](r{d - 2}, r{d - 1})")
        elif op in _INPLACE:
            cur_lines.append(f"r{d - 2} = _INPLACE[{op}](r{d - 2}, r{d - 1})")
        elif op == 106:
            if arg == 8:
                cur_lines.append(f"r{d - 2} = r{d - 2} is r{d - 1}")
            elif arg == 9:
                cur_lines.append(f"r{d - 2} = r{d - 2} is not r{d - 1}")
            elif arg == 6:
                cur_lines.append(f"r{d - 2} = r{d - 2} in r{d - 1}")
            elif arg == 7:
                cur_lines.append(f"r{d - 2} = r{d - 2} not in r{d - 1}")
            elif arg == 2:
                cur_lines.append(f"r{d - 2} = r{d - 2} == r{d - 1}")
            elif arg == 3:
                cur_lines.append(f"r{d - 2} = r{d - 2} != r{d - 1}")
            else:
                cur_lines.append(f"r{d - 2} = _cmp({arg}, r{d - 2}, r{d - 1})")
        elif op == 68:
            cur_lines.append(f"r{d - 1} = iter(r{d - 1})")
        elif op == 120:
            cur_lines.append("pass")
        elif op == 93:
            tgt = nxt_ip + arg
            if has_loop:
                cur_lines.append(f"try: r{d} = next(r{d - 1})")
                cur_lines.append(f"except StopIteration: pc = {tgt}; continue")
            else:
                return None
        elif op == 80:
            btgt = break_targets.get(start)
            if btgt is None:
                return None
            cur_lines.append(f"pc = {btgt}; continue")
        elif op == 119:
            cur_lines.append(f"pc = {arg}; continue")
        elif op in (110, 113):
            tgt = (nxt_ip + arg) if op == 110 else arg
            cur_lines.append(f"pc = {tgt}; continue" if has_loop else f"pc = {tgt}")
        elif op == 111:
            tgt = nxt_ip + arg
            if has_loop:
                cur_lines.append(f"if not r{d - 1}: pc = {tgt}; continue")
            else:
                cur_lines.append(f"if not r{d - 1}: pc = {tgt}")
                cur_lines.append(f"else: pc = {nxt_ip}")
        elif op == 112:
            tgt = nxt_ip + arg
            if has_loop:
                cur_lines.append(f"if r{d - 1}: pc = {tgt}; continue")
            else:
                cur_lines.append(f"if r{d - 1}: pc = {tgt}")
                cur_lines.append(f"else: pc = {nxt_ip}")
        else:
            return None
    if cur_off is not None:
        bblocks.append((cur_off, cur_lines))

    params = [f"v{i}" for i in range(n_pos)]
    extra_locals = [f"v{i}" for i in range(n_pos, n_locals)]
    helper_sig = (
        "ns=_c_ns, ns_get=_c_ns_get, consts=_c_consts, names=_c_names, "
        "names_local=_c_names_local, freevars=_c_freevars, "
        "_lg=_load_global, _la=_load_attr, _ga=getattr, _sa=setattr, _rv=_raise_varargs, "
        "_cmp=_py2_compare, _UNARY=_UNARY, _BINARY=_BINARY, _INPLACE=_INPLACE, "
        "_UNSET=_UNSET, _unpack_fwd=_unpack_fwd, _sl=_py2_slice, _ub=_unbound, "
        "_imp=_py2_import, _imp_from=_py2_import_from, _Py24Fn=Py24Function"
    )
    sig = f"({', '.join(params + [helper_sig])})" if params else f"({helper_sig})"
    lines = [f"def run{sig}:"]
    for i in range(0, len(extra_locals), 8):
        chunk = extra_locals[i:i + 8]
        lines.append(f"    {', '.join(chunk)} = {', '.join(['_UNSET'] * len(chunk))}")
    if not has_loop:
        lines.append("    pc = 0")
        for off, blines in bblocks:
            lines.append(f"    if pc == {off}:")
            for bl in blines:
                lines.append(f"        {bl}")
    else:
        lines.append("    pc = 0")
        lines.append("    while True:")
        for bi, (off, blines) in enumerate(bblocks):
            kw = "if" if bi == 0 else "elif"
            lines.append(f"        {kw} pc == {off}:")
            for bl in blines:
                lines.append(f"            {bl}")
        lines.append("        else:")
        lines.append("            return None")
    scope = {
        "_c_ns": globals_ns,
        "_c_ns_get": globals_ns.get,
        "_c_consts": code.co_consts,
        "_c_names": code.co_names,
        "_c_names_local": code.co_varnames,
        "_c_freevars": closure,
    }
    exec(compile("\n".join(lines), "<py24-hot>", "exec"), globals(), scope)
    return scope["run"]


def _unpack_fwd(items, count):
    values = list(items)
    if len(values) != count:
        raise ValueError(f"expected {count} values to unpack, got {len(values)}")
    return values


def _compile_hot(code, globals_ns, closure):
    """Lower bounded Python 2.4 functions to CPython. No game strings in source.

    Uses register-based CPython locals and direct .attr caches when possible;
    falls back to a stack dispatcher for cellvars/BREAK_LOOP.
    """
    bc = code.co_code
    if not 0 < len(bc) <= 4096:
        return None
    if any(k in code.co_names for k in ("eval", "locals", "globals")):
        return None
    if not code.co_cellvars:
        try:
            reg_fn = _compile_hot_regs(code, globals_ns, closure)
            if reg_fn is not None:
                return reg_fn
        except Exception:
            pass
    n_pos = code.co_argcount
    n_locals = len(code.co_varnames)
    cellvars = code.co_cellvars
    n_cell = len(cellvars)
    varnames = code.co_varnames
    cell_init_pairs = [(ci, varnames.index(nm)) for ci, nm in enumerate(cellvars) if nm in varnames]
    blocks = {}
    targets = {0}
    has_loop = False
    ip = 0
    while ip < len(bc):
        start = ip
        op = bc[ip]
        ip += 1
        arg = 0
        if op >= 90:
            if ip + 2 > len(bc):
                return None
            arg = bc[ip] | (bc[ip + 1] << 8)
            ip += 2
        if op == 124:
            if arg < n_pos:
                line = f"push(v{arg})"
            else:
                line = f"push(v{arg} if v{arg} is not _UNSET else _ub(names_local[{arg}]))"
        elif op == 125:
            line = f"v{arg} = pop()"
        elif op == 126:
            line = f"v{arg} = _UNSET"
        elif op == 135:
            line = f"push(cells[{arg}])"
        elif op == 136:
            line = f"push(cells[{arg}].value)"
        elif op == 137:
            line = f"cells[{arg}].value = pop()"
        elif op == 100:
            line = f"push(consts[{arg}])"
        elif op == 105:
            aname = code.co_names[arg]
            if _is_direct_attr(aname):
                line = f"s[-1] = s[-1].{aname}"
            elif aname in _PY2_DICT_ATTRS or aname == "sort":
                line = f"s[-1] = _la(s[-1], names[{arg}])"
            else:
                line = f"s[-1] = _ga(s[-1], names[{arg}])"
        elif op == 95:
            aname = code.co_names[arg]
            if _is_direct_attr(aname):
                line = f"_t = pop(); _t.{aname} = pop(); del _t"
            else:
                line = f"_sa(pop(), names[{arg}], pop())"
        elif op == 116:
            line = f"_gv = ns_get(names[{arg}], _UNSET); push(_gv if _gv is not _UNSET else _lg(ns, names[{arg}]))"
        elif op == 97:
            line = f"ns[names[{arg}]] = pop()"
        elif op == 107:
            line = f"_fl = pop(); push(_imp(names[{arg}], ns, {{}}, _fl)); del _fl"
        elif op == 108:
            line = f"push(_imp_from(s[-1], names[{arg}]))"
        elif op == 131:
            np_ = arg & 0xFF
            nk_ = (arg >> 8) & 0xFF
            if np_ > 16 or nk_ > 16:
                return None
            if nk_ == 0:
                if np_:
                    line = f"args = s[-{np_}:]; del s[-{np_}:]; push(pop()(*args)); del args"
                else:
                    line = "push(pop()())"
            else:
                line = (f"kw = {{}}; "
                        f"[_kw for _ in range({nk_}) for _v in (pop(),) for _k in (pop(),) for _kw in (kw.__setitem__(_k, _v),)]; "
                        + (f"args = s[-{np_}:]; del s[-{np_}:]; push(pop()(*args, **kw)); del args, kw"
                           if np_ else "push(pop()(**kw)); del kw"))
        elif op in (140, 141, 142):
            np_ = arg & 0xFF
            nk_ = (arg >> 8) & 0xFF
            if np_ > 16 or nk_ > 16:
                return None
            line = (
                f"_kwd = dict(pop()) if {op in (141, 142)} else {{}}; "
                f"_va = tuple(pop()) if {op in (140, 142)} else (); "
                f"_kw = {{}}; "
                f"[_ for _ in range({nk_}) for _v in (pop(),) for _k in (pop(),) for _ in (_kw.__setitem__(_k, _v),)]; "
                f"_kw.update(_kwd); "
                + (f"_pa = s[-{np_}:]; del s[-{np_}:]; push(pop()(*_pa, *_va, **_kw)); del _pa, _va, _kw, _kwd"
                   if np_ else "push(pop()(*_va, **_kw)); del _va, _kw, _kwd")
            )
        elif op == 132:
            line = (
                f"_fc = pop(); _defs = tuple(pop() for _ in range({arg}))[::-1]; "
                "push(_Py24Fn(_fc, ns, _defs, ())); del _fc, _defs"
            )
        elif op == 134:
            line = (
                "_fc = pop(); _nf = len(_fc.co_freevars)\n"
                "if _nf:\n"
                "    _cl = tuple(s[-_nf:]); del s[-_nf:]\n"
                "else:\n"
                "    _cl = ()\n"
                f"_defs = tuple(pop() for _ in range({arg}))[::-1]\n"
                "push(_Py24Fn(_fc, ns, _defs, _cl)); del _fc, _nf, _cl, _defs"
            )
        elif op == 130:
            if not 0 <= arg <= 3:
                return None
            if arg == 0:
                line = "_rv(0, ())"
            else:
                line = f"_rv({arg}, s[-{arg}:])"
        elif op == 83:
            line = "return pop()"
        elif op == 9:
            line = "pass"
        elif op == 1:
            line = "pop()"
        elif op == 2:
            line = "s[-1], s[-2] = s[-2], s[-1]"
        elif op == 3:
            line = "s[-1], s[-2], s[-3] = s[-2], s[-3], s[-1]"
        elif op == 5:
            line = "s[-1], s[-2], s[-3], s[-4] = s[-2], s[-3], s[-4], s[-1]"
        elif op == 4:
            line = "push(s[-1])"
        elif op == 99:
            line = f"s.extend(s[-{arg}:])"
        elif op == 92:
            line = f"s.extend(_unpack(pop(), {arg}))"
        elif op == 102:
            line = f"s[-{arg}:] = [tuple(s[-{arg}:])]" if arg else "push(())"
        elif op == 103:
            line = f"s[-{arg}:] = [s[-{arg}:]]" if arg else "push([])"
        elif op == 104:
            line = "push({})"
        elif op == 18:
            line = "_val = pop(); pop().append(_val); del _val"
        elif op == 133:
            line = "_st = pop(); _sp = pop(); _sa_ = pop(); push(slice(_sa_, _sp, _st)); del _st, _sp, _sa_" if arg == 3 else "_sp = pop(); _sa_ = pop(); push(slice(_sa_, _sp)); del _sp, _sa_"
        elif op == 60:
            line = "k = pop(); o = pop(); o[k] = pop(); del k, o"
        elif op == 61:
            line = "k = pop(); o = pop(); del o[k]; del k, o"
        elif 30 <= op <= 33:
            off = op - 30
            p_stop = "pop()" if (off & 2) else "None"
            p_start = "pop()" if (off & 1) else "None"
            line = f"st2 = {p_stop}; st1 = {p_start}; s[-1] = _sl(s[-1], st1, st2); del st1, st2"
        elif op in _UNARY:
            line = f"s[-1] = _UNARY[{op}](s[-1])"
        elif op == 25:
            line = "b = pop(); s[-1] = s[-1][b]; del b"
        elif op == 23:
            line = "b = pop(); s[-1] = s[-1] + b; del b"
        elif op == 24:
            line = "b = pop(); s[-1] = s[-1] - b; del b"
        elif op == 20:
            line = "b = pop(); s[-1] = s[-1] * b; del b"
        elif op in _BINARY or op in _INPLACE:
            table = "_BINARY" if op in _BINARY else "_INPLACE"
            line = f"b = pop(); s[-1] = {table}[{op}](s[-1], b); del b"
        elif op == 106:
            if arg == 8:
                line = "b = pop(); s[-1] = s[-1] is b; del b"
            elif arg == 9:
                line = "b = pop(); s[-1] = s[-1] is not b; del b"
            elif arg == 6:
                line = "b = pop(); s[-1] = s[-1] in b; del b"
            elif arg == 7:
                line = "b = pop(); s[-1] = s[-1] not in b; del b"
            elif arg == 2:
                line = "b = pop(); s[-1] = s[-1] == b; del b"
            elif arg == 3:
                line = "b = pop(); s[-1] = s[-1] != b; del b"
            else:
                line = f"b = pop(); s[-1] = _cmp({arg}, s[-1], b); del b"
        elif op == 68:
            line = "s[-1] = iter(s[-1])"
        elif op == 120:
            has_loop = True
            target = ip + arg
            targets.update((target, ip))
            line = f"bstack.append(({target}, len(s)))"
        elif op == 87:
            has_loop = True
            line = "bstack.pop()"
        elif op == 93:
            has_loop = True
            target = ip + arg
            targets.update((target, ip))
            line = ("try: push(next(s[-1]))\n"
                    f"except StopIteration: pop(); pc = {target}; continue")
        elif op == 80:
            has_loop = True
            line = "btgt, bh = bstack.pop(); del s[bh:]; pc = btgt; continue"
        elif op == 119:
            has_loop = True
            targets.add(arg)
            line = f"pc = {arg}; continue"
        elif op == 113:
            if arg <= start:
                has_loop = True
            targets.update((arg, ip))
            line = (110, arg)
        elif op in (110, 111, 112):
            target = ip + arg
            targets.update((target, ip))
            line = (op, target)
        else:
            return None
        blocks[start] = line

    if not targets.issubset(blocks.keys() | {ip}):
        return None
    params = [f"v{i}" for i in range(n_pos)]
    extra_locals = [f"v{i}" for i in range(n_pos, n_locals)]
    helper_sig = (
        "ns=_c_ns, ns_get=_c_ns_get, consts=_c_consts, names=_c_names, "
        "names_local=_c_names_local, freevars=_c_freevars, "
        "_lg=_load_global, _la=_load_attr, _ga=getattr, _sa=setattr, _rv=_raise_varargs, "
        "_cmp=_py2_compare, _UNARY=_UNARY, _BINARY=_BINARY, _INPLACE=_INPLACE, "
        "_UNSET=_UNSET, _unpack=_unpack, _sl=_py2_slice, _ub=_unbound, "
        "_imp=_py2_import, _imp_from=_py2_import_from, _Py24Fn=Py24Function, _Cell=_Cell"
    )
    sig = f"({', '.join(params + [helper_sig])})" if params else f"({helper_sig})"
    lines = [f"def run{sig}:", "    s = []", "    push, pop = s.append, s.pop"]
    for i in range(0, len(extra_locals), 8):
        chunk = extra_locals[i:i + 8]
        lines.append(f"    {', '.join(chunk)} = {', '.join(['_UNSET'] * len(chunk))}")
    if n_cell:
        lines.append(f"    cells = [_Cell() for _ in range({n_cell})] + list(freevars)")
        for ci, vi in cell_init_pairs:
            lines.append(f"    if v{vi} is not _UNSET: cells[{ci}].value = v{vi}")
    else:
        lines.append("    cells = freevars")
    if not has_loop:
        lines.append("    pc = 0")
        indent = "    "
        for offset, line in blocks.items():
            if offset and offset in targets:
                lines.append(f"    if pc <= {offset}:")
                indent = "        "
            if isinstance(line, tuple):
                op, target = line
                test = {110: "", 111: "if not s[-1]: ", 112: "if s[-1]: "}[op]
                lines.append(f"{indent}{test}pc = {target}")
            else:
                for sub in line.splitlines():
                    lines.append(indent + sub)
    else:
        lines.append("    bstack = []")
        lines.append("    pc = 0")
        ordered = sorted(blocks.items())
        bblocks = []
        cur_off = None
        cur_lines = []
        for idx, (offset, line) in enumerate(ordered):
            if cur_off is None or offset in targets:
                if cur_off is not None:
                    cur_lines.append(f"pc = {offset}; continue")
                    bblocks.append((cur_off, cur_lines))
                cur_off = offset
                cur_lines = []
            if isinstance(line, tuple):
                op, target = line
                if op == 110:
                    cur_lines.append(f"pc = {target}; continue")
                elif op == 111:
                    cur_lines.append(f"if not s[-1]: pc = {target}; continue")
                else:
                    cur_lines.append(f"if s[-1]: pc = {target}; continue")
            else:
                cur_lines.extend(line.splitlines())
        if cur_off is not None:
            bblocks.append((cur_off, cur_lines))
        lines.append("    while True:")
        for bi, (off, blines) in enumerate(bblocks):
            kw = "if" if bi == 0 else "elif"
            lines.append(f"        {kw} pc == {off}:")
            for bl in blines:
                lines.append(f"            {bl}")
        lines.append("        else:")
        lines.append("            return None")
    scope = {
        "_c_ns": globals_ns,
        "_c_ns_get": globals_ns.get,
        "_c_consts": code.co_consts,
        "_c_names": code.co_names,
        "_c_names_local": code.co_varnames,
        "_c_freevars": closure,
    }
    exec(compile("\n".join(lines), "<py24-hot>", "exec"), globals(), scope)
    return scope["run"]


def _unbound(name):
    raise UnboundLocalError(f"local variable {name!r} referenced before assignment")


class Py24Function:
    def __init__(self, code, globals_ns, defaults=(), closure=()):
        self._warmup = 2
        self._compiled = None
        self._needs_frame = any(k in code.co_names for k in ("eval", "locals", "globals"))
        self._n_pos = code.co_argcount
        self._min_pos = self._n_pos - len(defaults)
        self._simple = not (code.co_flags & (_CO_GENERATOR | _CO_VARARGS | _CO_VARKEYWORDS))
        self.__code__ = code
        self.__globals__ = globals_ns
        self.__defaults__ = defaults
        self.__closure__ = closure
        self.__name__ = code.co_name
        self.__doc__ = code.co_consts[0] if code.co_consts and isinstance(code.co_consts[0], str) else None

    def __get__(self, obj, objtype=None):
        if obj is None:
            return self
        return _types.MethodType(self, obj)

    def __repr__(self):
        return f"<py24 function {self.__name__} at {id(self):#x}>"

    def __call__(self, *args, **kwargs):
        compiled = self._compiled
        if compiled is not None and not kwargs and len(args) == self._n_pos:
            return compiled(*args)
        code = self.__code__
        n_pos = self._n_pos
        if not kwargs and self._simple and self._min_pos <= len(args) <= n_pos:
            if len(args) < n_pos:
                args = args + self.__defaults__[len(args) - self._min_pos:]
            if self._warmup:
                self._warmup -= 1
                if not self._warmup and not self._needs_frame:
                    compiled = _compile_hot(code, self.__globals__, self.__closure__)
                    self._compiled = compiled
            if compiled is not None:
                return compiled(*args)
            varnames = code.co_varnames
            fast = list(args) + [_UNSET] * (len(varnames) - n_pos)
            if code.co_cellvars:
                cells = [_Cell() for _ in range(len(code.co_cellvars))] + list(self.__closure__)
                for ci, nm in enumerate(code.co_cellvars):
                    if nm in varnames:
                        vi = varnames.index(nm)
                        if fast[vi] is not _UNSET:
                            cells[ci].value = fast[vi]
            else:
                cells = self.__closure__
            return _exec_code(code, self.__globals__, {}, fast, cells, needs_frame=self._needs_frame)
        varnames = code.co_varnames
        fast = [_UNSET] * len(varnames)
        defaults = self.__defaults__
        def_offset = n_pos - len(defaults)
        for i in range(min(len(args), n_pos)):
            fast[i] = args[i]
        extra_pos = args[n_pos:]
        extra_kw = {}
        for k, v in kwargs.items():
            if k in varnames[:n_pos]:
                idx = varnames.index(k)
                if fast[idx] is not _UNSET:
                    raise TypeError(f"{self.__name__}() got multiple values for argument {k!r}")
                fast[idx] = v
            else:
                extra_kw[k] = v
        for i in range(n_pos):
            if fast[i] is _UNSET:
                di = i - def_offset
                if 0 <= di < len(defaults):
                    fast[i] = defaults[di]
                else:
                    raise TypeError(f"{self.__name__}() missing required argument {varnames[i]!r}")
        idx = n_pos
        if code.co_flags & _CO_VARARGS:
            fast[idx] = extra_pos
            idx += 1
        elif extra_pos:
            raise TypeError(f"{self.__name__}() takes {n_pos} positional arguments but {len(args)} were given")
        if code.co_flags & _CO_VARKEYWORDS:
            fast[idx] = extra_kw
        elif extra_kw:
            bad = next(iter(extra_kw))
            raise TypeError(f"{self.__name__}() got an unexpected keyword argument {bad!r}")
        n_cell = len(code.co_cellvars)
        cells = [_Cell() for _ in range(n_cell)] + list(self.__closure__)
        for ci, nm in enumerate(code.co_cellvars):
            if nm in varnames:
                vi = varnames.index(nm)
                if fast[vi] is not _UNSET:
                    cells[ci].value = fast[vi]
        return _exec_code(
            code, self.__globals__, {}, fast_locals=fast, cells=cells,
            is_gen=bool(code.co_flags & _CO_GENERATOR),
        )


class _ZipPy24Loader(_abc.Loader):
    def __init__(self, zf, entry, is_pkg):
        self._zf = zf
        self._entry = entry
        self._is_pkg = is_pkg

    def create_module(self, spec):
        return None

    def exec_module(self, module):
        raw = self._zf.read(self._entry)
        if len(raw) < 8:
            raise ImportError(f"invalid .pyc: {self._entry}")
        code = loads_marshal_24(raw[8:])
        module.__file__ = self._entry
        if self._is_pkg:
            module.__path__ = [self._entry.rsplit("/", 1)[0]]
            module.__package__ = module.__name__
        else:
            module.__package__ = module.__name__.rsplit(".", 1)[0] if "." in module.__name__ else ""
        _exec_code(code, module.__dict__, module.__dict__)


class _ScriptsPakFinder(_abc.MetaPathFinder):
    def __init__(self, zip_paths, mod_dirs=()):
        self._zips = []
        self._mod_dirs = [_Path(d) for d in mod_dirs]
        self._index = {}
        for zp in zip_paths:
            p = _Path(zp)
            if not p.is_file():
                continue
            zf = _zipfile.ZipFile(p, "r")
            self._zips.append(zf)
            for name in zf.namelist():
                if not name.endswith(".pyc"):
                    continue
                norm = name[:-4].replace("\\", "/")
                if norm.endswith("/__init__"):
                    mod = norm[:-9].replace("/", ".")
                    self._index.setdefault(mod, (zf, name, True))
                else:
                    mod = norm.replace("/", ".")
                    self._index.setdefault(mod, (zf, name, False))

    def _find_mod_script(self, fullname):
        rel = fullname.replace(".", "/")
        for m in reversed(self._mod_dirs):
            base = m / "Scripts"
            pkg = base / rel / "__init__.py"
            if pkg.is_file():
                return pkg, True
            mod = base / (rel + ".py")
            if mod.is_file():
                return mod, False
        return None

    def find_spec(self, fullname, path, target=None):
        mod_hit = self._find_mod_script(fullname)
        if mod_hit is not None:
            mod_path, is_pkg = mod_hit
            return _util.spec_from_file_location(
                fullname,
                str(mod_path),
                submodule_search_locations=[str(mod_path.parent)] if is_pkg else None,
            )
        hit = self._index.get(fullname)
        if hit is None:
            for extra in _sys.path:
                if not extra or _Path(extra).is_absolute():
                    continue
                prefix = extra.replace("\\", "/").strip("/").replace("/", ".")
                if prefix:
                    cand = f"{prefix}.{fullname}"
                    hit = self._index.get(cand)
                    if hit is not None:
                        break
        if hit is None:
            return None
        zf, entry, is_pkg = hit
        loader = _ZipPy24Loader(zf, entry, is_pkg)
        return _util.spec_from_loader(fullname, loader, is_package=is_pkg)


def _install_py2_shims():
    import os as _os
    import Tanita2

    if "APPDATA" not in _os.environ:
        data_home = _Path.home() / ".local/share"
        data_home.mkdir(parents=True, exist_ok=True)
        _os.environ["APPDATA"] = str(data_home)

    if "__builtin__" not in _sys.modules:
        b = _types.ModuleType("__builtin__")
        b.__dict__.update(_builtins.__dict__)
        b.map = _py2_map
        b.filter = _py2_filter
        b.zip = _py2_zip
        b.range = _py2_range
        b.xrange = range
        b.unicode = str
        b.basestring = str
        b.long = int
        b.file = open
        _sys.modules["__builtin__"] = b
    # Ensure Python 2 builtins are visible to py24 bytecode
    for k, v in _PY2_BUILTINS.items():
        if k not in ("eval", "globals", "locals", "ord", "chr") and not hasattr(_builtins, k):
            setattr(_builtins, k, v)
    if "StringIO" not in _sys.modules:
        sio = _types.ModuleType("StringIO")
        sio.StringIO = _io.StringIO
        _sys.modules["StringIO"] = sio
    if "cStringIO" not in _sys.modules:
        csio = _types.ModuleType("cStringIO")
        csio.StringIO = _io.StringIO
        csio.InputType = _io.StringIO
        csio.OutputType = _io.StringIO
        _sys.modules["cStringIO"] = csio
    for tname, tval in (
        ("NoneType", type(None)),
        ("BooleanType", bool),
        ("IntType", int),
        ("LongType", int),
        ("FloatType", float),
        ("StringType", str),
        ("UnicodeType", str),
        ("StringTypes", (str,)),
        ("TupleType", tuple),
        ("ListType", list),
        ("DictType", dict),
        ("ClassType", type),
        ("InstanceType", object),
        ("ObjectType", object),
        ("TypeType", type),
        ("SliceType", slice),
        ("EllipsisType", type(Ellipsis)),
    ):
        if not hasattr(_types, tname):
            setattr(_types, tname, tval)
    if "cPickle" not in _sys.modules:
        _sys.modules["cPickle"] = _pickle
    if "psyco" not in _sys.modules:
        p = _types.ModuleType("psyco")
        p.full = lambda *a, **kw: None
        p.bind = lambda *a, **kw: None
        p.profile = lambda *a, **kw: None
        _sys.modules["psyco"] = p
    if "weakmethod" not in _sys.modules:
        wm = _types.ModuleType("weakmethod")

        class WeakMethod:
            def __init__(self, f):
                if hasattr(f, "__func__") and getattr(f, "__self__", None) is not None:
                    self._obj = _weakref.ref(f.__self__)
                    self._func = f.__func__
                else:
                    self._obj = None
                    self._func = f

            def __call__(self, *args, **kwargs):
                if self._obj is None:
                    return self._func(*args, **kwargs)
                obj = self._obj()
                if obj is None:
                    return None
                return self._func(obj, *args, **kwargs)

        wm.WeakMethod = WeakMethod
        _sys.modules["weakmethod"] = wm
    logger = Tanita2._PythonLogger()
    if not hasattr(_sys, "python_logger"):
        _sys.python_logger = logger
    for stream_name in ("stdout", "stderr"):
        st = getattr(_sys, stream_name)
        for mname in ("write_warning", "write_debug", "write_error", "traceback", "separator", "engine_traceback"):
            if not hasattr(st, mname):
                try:
                    setattr(st, mname, getattr(logger, mname))
                except Exception:
                    pass


def _config_values(cfg_path):
    conf = {}
    if cfg_path.is_file():
        for raw in cfg_path.read_text(encoding="cp1251", errors="replace").splitlines():
            line = raw.split("#", 1)[0].strip()
            if "=" not in line:
                continue
            k, v = line.split("=", 1)
            k, v = k.strip(), v.strip()
            vl = v.lower()
            if vl == "true":
                conf[k] = True
            elif vl == "false":
                conf[k] = False
            else:
                try:
                    conf[k] = int(v)
                except ValueError:
                    conf[k] = v
    return conf


def _parse_config(game_dir):
    conf = {
        "width": 1024,
        "height": 768,
        "actual_width": 1024,
        "actual_height": 768,
        "windowed": True,
        "refresh_rate": 60,
        "vertical_sync": True,
        "display_log_file": False,
        "disable_file_cache": False,
        "enable_dds_load": False,
        "use_pack_loader": True,
        "sound_sample_rate": 48000,
        "sound_bits_per_sample": 16,
        "use_wx_log": False,
        "console": False,
        "verbose": False,
        "vmem_hyst": 20,
        "video_memory_limit": -1,
        "free_sysmem_threshold": 128,
        "left_handed_mouse": False,
        "enable_render_to_texture": True,
        "do_profile": False,
        "music_volume": 65,
        "sound_volume": 100,
        "video_volume": 100,
        "use_startup_location": False,
        "print_fps": False,
        "use_saves_dir": False,
        "x": 0,
        "y": 0,
        "debug": False,
        "editor": False,
        "use_dds_cache": False,
        "script_path": "",
        "config_filename": str(_Path(game_dir) / "config.info"),
    }
    conf.update(_config_values(_Path(game_dir) / "config.info"))
    conf["debug"] = False
    conf["windowed"] = True
    return conf


def _restore_positions(core, params, api):
    # Some T2 saves contain only the dotted keys. The legacy trigger tests
    # for the bare names instead, before the location finishes spawning actors.
    for name in ("active_character", "second_character"):
        key = name + ".position"
        if name in params or key not in params:
            continue
        actor = getattr(core, name, None)
        if isinstance(actor, api.GameObject):
            actor.position = api.vec2(*params[key])


def _atomic_copy(src, dst):
    import os as _os
    data = _Path(src).read_bytes()
    tmp = f"{dst}.tmp.{_os.getpid()}"
    p = _Path(tmp)
    p.write_bytes(data)
    _os.replace(tmp, dst)


def _get_settings():
    core = _sys.modules.get("Lib.World.Core")
    settings = getattr(core, "settings", None)
    save_file = getattr(settings, "file", None)
    if not save_file:
        raise RuntimeError("save file not initialized")
    return settings, str(save_file)


def _slot_paths(save_file, slot):
    if not (1 <= int(slot) <= 3):
        raise ValueError(f"invalid save slot: {slot}")
    base = f"{save_file}.quick{int(slot)}"
    return base, base + ".meta"


def _current_location_name():
    core = _sys.modules.get("Lib.World.Core")
    eng = getattr(core, "engine", None)
    loc = getattr(eng, "current_location", None)
    return str(getattr(loc, "name", "") or "")


def quick_save_slot(slot=1):
    import time as _time
    settings, save_file = _get_settings()
    slot_path, meta_path = _slot_paths(save_file, slot)
    save_fn = getattr(settings, "save", None)
    if callable(save_fn):
        save_fn()
    if not _Path(save_file).is_file():
        raise RuntimeError("save file missing")
    _atomic_copy(save_file, slot_path)
    loc = _current_location_name() or "-"
    ts = _time.strftime("%Y-%m-%d %H:%M")
    _Path(meta_path).write_text(f"{loc}|{ts}", encoding="utf-8")
    return f"Слот {int(slot)} сохранён ({loc})"


def quick_load_slot(slot=1):
    settings, save_file = _get_settings()
    slot_path, _ = _slot_paths(save_file, slot)
    src = _Path(slot_path)
    if not src.is_file() and int(slot) == 1:
        legacy = _Path(save_file + ".quick")
        if legacy.is_file():
            src = legacy
    if not src.is_file():
        raise RuntimeError(f"слот {int(slot)} пуст")
    if _Path(save_file).is_file() and _Path(save_file).stat().st_size > 0:
        try:
            _atomic_copy(save_file, save_file + ".bak")
        except OSError:
            pass
    _atomic_copy(str(src), save_file)
    load_fn = getattr(settings, "load", None)
    if callable(load_fn):
        load_fn()
    return f"Слот {int(slot)} восстановлен (загрузите в меню)"


def list_quick_slots():
    try:
        _, save_file = _get_settings()
    except RuntimeError:
        return [(1, "", ""), (2, "", ""), (3, "", "")]
    out = []
    for slot in (1, 2, 3):
        slot_path, meta_path = _slot_paths(save_file, slot)
        p = _Path(slot_path)
        if not p.is_file() and slot == 1:
            legacy = _Path(save_file + ".quick")
            if legacy.is_file():
                p = legacy
        if not p.is_file():
            out.append((slot, "", ""))
            continue
        mp = _Path(meta_path)
        if mp.is_file():
            raw = mp.read_text(encoding="utf-8", errors="replace").strip()
            loc, _, ts = raw.partition("|")
            out.append((slot, loc or "save", ts))
        else:
            out.append((slot, "save", ""))
    return out


def quick_save_snapshot():
    return quick_save_slot(1)


def quick_load_snapshot():
    return quick_load_slot(1)


_LOCATIONS_CACHE = None


def list_locations():
    global _LOCATIONS_CACHE
    if _LOCATIONS_CACHE is not None:
        return list(_LOCATIONS_CACHE)
    import re as _re
    found = set()
    for finder in _sys.meta_path:
        if isinstance(finder, _ScriptsPakFinder):
            for zf in finder._zips:
                for name in zf.namelist():
                    norm = name.replace("\\", "/")
                    m = _re.match(r"^World/(Location[0-9A-Za-z_]+)/__init__\.pyc$", norm)
                    if m:
                        found.add(m.group(1))
    _LOCATIONS_CACHE = sorted(found)
    return list(_LOCATIONS_CACHE)


def collect_hotspots():
    import re as _re
    import Tanita2

    world = _sys.modules.get("Lib.World")
    runtime = getattr(world, "_engine", None)
    loc = getattr(runtime, "location", None)
    out = []
    seen = set()
    centroids = []
    generic = {"over", "click", "take", "apply", "region", "zone"}

    def hidden(obj):
        if obj is None:
            return False
        if getattr(obj, "visible", None) is False:
            return True
        if getattr(obj, "enabled", None) is False:
            return True
        if getattr(obj, "is_enabled", None) is False:
            return True
        return False

    def scan(obj, key="", path="", depth=0):
        if depth > 10 or obj is None:
            return
        oid = id(obj)
        if oid in seen:
            return
        seen.add(oid)
        if type(obj).__name__ == "Region":
            parent = getattr(obj, "parent", None)
            if hidden(obj) or hidden(parent):
                return
            pts = getattr(obj, "_pts", None)
            if not pts or len(pts) < 3:
                return
            try:
                wpts = obj._world_points_xy(obj._xy_points())
            except Exception:
                return
            xs = [p[0] for p in wpts]
            ys = [p[1] for p in wpts]
            x0, x1 = min(xs), max(xs)
            y0, y1 = min(ys), max(ys)
            if x1 - x0 < 4.0 and y1 - y0 < 4.0:
                return
            cx = (x0 + x1) * 0.5
            cy = (y0 + y1) * 0.5
            if not (-20.0 <= cx <= 1044.0 and -20.0 <= cy <= 788.0):
                return
            for px, py in centroids:
                if (cx - px) ** 2 + (cy - py) ** 2 < 14.0 * 14.0:
                    return
            is_exit = "Junctions" in path or "Pass_location" in path
            m = _re.search(r"Pass_location([0-9A-Za-z_]+)", path)
            if m:
                label = f"-> Loc{m.group(1)}"
            else:
                parts = [p for p in path.split("/") if p]
                label = key
                if label.lower() in generic and len(parts) >= 2:
                    label = parts[-2]
            centroids.append((cx, cy))
            out.append((float(cx), float(cy), str(label), bool(is_exit)))
            return
        objs = getattr(obj, "objects", None)
        if objs is not None:
            try:
                items = list(objs.items())
            except Exception:
                items = ()
            for ck, child in items:
                ck_s = str(ck)
                cpath = f"{path}/{ck_s}" if path else ck_s
                scan(child, ck_s, cpath, depth + 1)

    scan(loc)
    return out


_LOADED_MODS = []


def discover_mods(game_dir):
    import os as _os
    roots = [_Path(game_dir) / "Mods"]
    appdata = _os.environ.get("APPDATA")
    if appdata:
        roots.append(_Path(appdata) / "Mods")
    found = []
    for base in roots:
        if not base.is_dir():
            continue
        for entry in sorted(base.iterdir(), key=lambda p: p.name.lower()):
            if entry.is_dir() and not entry.name.startswith((".", "_")):
                found.append(str(entry.resolve()))
    return found


def list_mods():
    return [_Path(p).name for p in _LOADED_MODS]


def jump_to_location(name):
    world = _sys.modules.get("Lib.World")
    core = _sys.modules.get("Lib.World.Core")
    runtime = getattr(world, "_engine", None)
    load = getattr(runtime, "load_location", None)
    if not callable(load):
        raise RuntimeError("engine.load_location unavailable")
    msgs = getattr(core, "messages", None)
    if msgs is not None and not str(name).startswith(("Launcher", "Interface_")):
        try:
            msgs.send("MainMenu", "Hide")
        except Exception:
            pass
    load(name)
    if msgs is not None and not str(name).startswith(("Launcher", "Interface_")):
        try:
            msgs.send("Tray", "Enable")
        except Exception:
            pass


def collect_debug_geometry():
    import Tanita2

    world = _sys.modules.get("Lib.World")
    runtime = getattr(world, "_engine", None)
    loc = getattr(runtime, "location", None)
    walk_polys = []
    block_polys = []
    region_polys = []
    seen = set()
    block_ids = set()

    def poly_of(reg):
        pts = getattr(reg, "_pts", None)
        if not pts or len(pts) < 3:
            return None
        try:
            return [(float(x), float(y)) for x, y in reg._world_points_xy(reg._xy_points())]
        except Exception:
            return None

    def scan(obj, depth=0):
        if depth > 10 or obj is None:
            return
        oid = id(obj)
        if oid in seen:
            return
        seen.add(oid)
        if isinstance(obj, Tanita2.PathFindRegion):
            poly = poly_of(obj)
            if poly:
                walk_polys.append(poly)
            bregs = getattr(obj, "block_regions", None)
            if bregs is not None:
                try:
                    for br in Tanita2._iter_regions(bregs):
                        block_ids.add(id(br))
                        bp = poly_of(br)
                        if bp:
                            block_polys.append(bp)
                except Exception:
                    pass
        elif isinstance(obj, Tanita2.Region):
            if oid not in block_ids:
                rp = poly_of(obj)
                if rp:
                    region_polys.append(rp)
        objs = getattr(obj, "objects", None)
        if objs is not None:
            try:
                children = list(objs.values())
            except Exception:
                children = ()
            for child in children:
                scan(child, depth + 1)

    scan(loc)
    path_pts = [(float(x), float(y)) for x, y in getattr(Tanita2, "_last_debug_path", ())]
    return walk_polys, block_polys, region_polys, path_pts


def boot_game(game_dir):
    """Mount game_dir/Data, install Scripts2..4.pak Python 2.4 loader, and call Lib.engine.on_init(0)."""
    import Tanita2

    # Embedded Python uses the system ANSI code page for redirected Windows logs.
    if _sys.platform == "win32":
        for stream in (_sys.stdout, _sys.stderr):
            if hasattr(stream, "reconfigure"):
                stream.reconfigure(encoding="utf-8", errors="backslashreplace", line_buffering=True)
    root = _Path(game_dir).resolve()
    if root.name.lower() == "data" and (root / "Resource.toc").is_file():
        root = root.parent
    data_dir = root / "Data"
    if not (data_dir / "Resource.toc").is_file():
        raise FileNotFoundError(f"Resource.toc not found in {data_dir}")
    _install_py2_shims()
    # The game draws its own cursor unless a script requests the OS pointer.
    Tanita2.show_cursor(False)
    Tanita2.session.set_game_root(str(root))
    mods = discover_mods(root)
    global _LOADED_MODS
    _LOADED_MODS = list(mods)
    Tanita2.set_mod_dirs(mods)
    Tanita2.mount_archive(str(data_dir))
    pak_paths = [data_dir / f"Scripts{i}.pak" for i in (2, 3, 4)]
    _sys.meta_path[:] = [f for f in _sys.meta_path if not isinstance(f, _ScriptsPakFinder)]
    _sys.meta_path.insert(0, _ScriptsPakFinder(pak_paths, mods))
    conf = _parse_config(root)
    import importlib as _importlib
    Lib = _importlib.import_module("Lib")
    Tanita2._text_viewport = (conf["width"], conf["height"])
    Lib.configure(conf)
    engine = _importlib.import_module("Lib.engine")
    engine.on_init(0)
    world = _sys.modules.get("Lib.World")
    runtime = getattr(world, "_engine", None)
    core = _sys.modules.get("Lib.World.Core")
    settings = getattr(core, "settings", None)
    orig_save = getattr(settings, "save", None)
    if callable(orig_save):
        def _safe_save(*args, **kwargs):
            save_file = getattr(settings, "file", None)
            if save_file:
                p = _Path(save_file)
                if p.is_file() and p.stat().st_size > 0:
                    try:
                        _atomic_copy(save_file, str(save_file) + ".bak")
                    except OSError:
                        pass
            return orig_save(*args, **kwargs)
        settings.__dict__["save"] = _safe_save
    load = getattr(runtime, "load_game", None)
    if core is not None and callable(load):
        def load_game(params):
            result = load(params)
            _restore_positions(core, params, Tanita2)
            return result
        runtime.load_game = load_game
    return engine, conf
