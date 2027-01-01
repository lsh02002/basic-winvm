Struct Point
    X As Integer
    Y As Integer
End Struct

Type Rectangle
    Position As Point
    Width As Integer
    Height As Integer
End Type

Dim r As Rectangle

r.Position.X = 10
r.Position.Y = 20
r.Width = 100
r.Height = 50

Print r.Position.X
Print r.Position.Y
Print Area(r)

Dim copy As Rectangle = r

copy.Width = 200

Print r.Width
Print copy.Width

Function Area(rect As Rectangle) As Integer
    Return rect.Width * rect.Height
End Function