# Ported from Evgenii Zhirnov/tanita2_editor_python (MIT, 2025) / Trickster Games (2007).
import math
import Tanita2


class Point(Tanita2.Point):
    def distance(self, point1, point2):
        return math.hypot(point2.x - point1.x, point2.y - point1.y)

    def bezier(self, points, k):
        return Tanita2.Point.bezier(self, points, k)
