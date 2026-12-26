from random import randint, uniform as random
from Tanita2 import *
from .Messages import Messages
from .Timer import Timer
from .States import TimerState
from .Point import Point
from .Regions import (
    Region, ZRegion, BlockRegion, WalkRegion,
    block_region_refs, walk_region_refs, z_region_client_refs,
)
from .Cursor import (
    Cursor, Regions,
    CURSOR_NORMAL, CURSOR_ACTIVE, CURSOR_TAKE, CURSOR_APPLY,
    CURSOR_IGNORE, CURSOR_GOTO, CURSOR_TALK,
)
from .Location import Location

RESOURCE_TYPE_WAV = ResourceType.RESOURCE_TYPE_WAV
RESOURCE_TYPE_RGN = ResourceType.RESOURCE_TYPE_RGN
RESOURCE_TYPE_PTH = ResourceType.RESOURCE_TYPE_PTH
RESOURCE_TYPE_PNG = ResourceType.RESOURCE_TYPE_PNG
RESOURCE_TYPE_OGG = ResourceType.RESOURCE_TYPE_OGG

messages = Messages()
timer = Timer()
from .Settings import Settings
