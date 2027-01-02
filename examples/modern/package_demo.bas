Import "package_math.bas"

Sub ShowResult()
    Dim resultValue As Integer = PackageMath.Twice(21)
    GuiSetText(2, "Result: " + Str$(resultValue))
End Sub

GuiWindowOpen(1, "Basic-WinVM standalone EXE", 460, 230)
GuiAddControl("Label", 2, "Click the button to test compiled module", 20, 25, 410, 32)
GuiAddControl("Button", 3, "Calculate 21 x 2", 20, 80, 200, 38)
GuiAddHandler(3, "Click", AddressOf ShowResult)
GuiRun()
