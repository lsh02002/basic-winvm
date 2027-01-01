Import "counter.bas"
Import "geometry.bas"

Call Counter.Increase()
Call Counter.Increase()

Print Counter.GetCount()

Dim p As Geometry.Point

p.X = 10
p.Y = 20

Print p.X
Print p.Y