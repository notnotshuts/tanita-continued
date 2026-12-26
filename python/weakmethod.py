import weakref
from types import MethodType


class WeakMethod:
    def __init__(self, func):
        self.target = weakref.WeakMethod(func) if isinstance(func, MethodType) else lambda: func

    def __bool__(self):
        return self.target() is not None

    def __call__(self, *args, **kwargs):
        func = self.target()
        if func is not None:
            return func(*args, **kwargs)
