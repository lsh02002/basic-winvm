Dim lastX As Integer
Dim lastY As Integer
Dim drawing As Boolean

Sub StartDrawing()
    If GuiEventButton() = 1 Then
        lastX = GuiEventX()
        lastY = GuiEventY()
        drawing = True
    End If
End Sub

Sub MoveDrawing()
    If drawing Then
        If GuiEventButtons() = 1 Then
            Dim x As Integer = GuiEventX()
            Dim y As Integer = GuiEventY()

            GuiCanvasLine(3, lastX, lastY, x, y, 255, 2)

            lastX = x
            lastY = y
        Else
            drawing = False
        End If
    End If
End Sub

Sub StopDrawing()
    drawing = False
End Sub

Sub ClearCanvas()
    GuiCanvasClear(3, 16777215)
End Sub

Sub ShowKey()
    GuiSetText(5, "Key: " + Str$(GuiEventKey()))
End Sub

Sub DoubleClicked()
    GuiSetText(5, "DoubleClick detected")
End Sub

GuiWindowOpen(1, "Designer test", 850, 520)

' 왼쪽 Panel
GuiAddControl("Panel", 1, "", 0, 0, 210, 400)
GuiControlDock(1, "Left")

' Splitter
GuiAddControl("Splitter", 2, "", 210, 0, 8, 400)
GuiControlDock(2, "Left")
GuiSplitterBind(2, 1, 120, 420)

' Canvas
GuiAddControl("Canvas", 3, "", 220, 0, 600, 400)
GuiControlDock(3, "Fill")

' Panel 내부 Control
GuiAddChild(1, "Button", 4, "Clear", 10, 10, 100, 32)
GuiAddChild(1, "Label", 5, "Mouse and key test", 10, 55, 190, 30)
GuiAddChild(1, "TextBox", 6, "", 10, 90, 180, 26)

' Font 설정
GuiControlFont(4, "Segoe UI", 12, True, False, False)
GuiControlFont(5, "Segoe UI", 11, False, False, False)
GuiControlFont(3, "Consolas", 13, False, False, False)

' Drawing
GuiCanvasClear(3, 16777215)

GuiCanvasRect(3, 30, 30, 150, 90, 16711680, False)

GuiCanvasEllipse(3, 205, 30, 120, 90, 32768, True)

GuiCanvasText(3, 30, 135, "Draw with the left mouse button", 0)

' Event Handler
GuiAddHandler(3, "MouseDown", AddressOf StartDrawing)
GuiAddHandler(3, "MouseMove", AddressOf MoveDrawing)
GuiAddHandler(3, "MouseUp", AddressOf StopDrawing)

GuiAddHandler(3, "DoubleClick", AddressOf DoubleClicked)

GuiAddHandler(3, "KeyDown", AddressOf ShowKey)
GuiAddHandler(6, "KeyDown", AddressOf ShowKey)

GuiAddHandler(4, "Click", AddressOf ClearCanvas)

GuiRun()
