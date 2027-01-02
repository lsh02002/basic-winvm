' Basic-WinVM Visual Form Designer v0.3
Const surfaceX As Integer = 16
Const surfaceY As Integer = 40
Const formW As Integer = 540
Const formH As Integer = 420

Dim itemKind(63) As String
Dim itemText(63) As String
Dim itemX(63) As Integer
Dim itemY(63) As Integer
Dim itemW(63) As Integer
Dim itemH(63) As Integer
Dim itemId(63) As Integer
Dim itemAction(63) As String

Dim history As List = New List()
Dim historyPos As Integer = -1

Dim stageKind(63) As String
Dim stageText(63) As String
Dim stageAction(63) As String
Dim stageX(63) As Integer
Dim stageY(63) As Integer
Dim stageW(63) As Integer
Dim stageH(63) As Integer
Dim stageId(63) As Integer

Dim decodeText As String
Dim decodePos As Integer

Dim editorPath As String = ""
Dim editorSaved As String = ""

Dim itemCount As Integer = 0
Dim nextId As Integer = 1
Dim picked As Integer = -1
Dim dragMode As Integer = 0
Dim startX As Integer
Dim startY As Integer
Dim baseX As Integer
Dim baseY As Integer
Dim baseW As Integer
Dim baseH As Integer

Function ClampNum(n As Integer, lo As Integer, hi As Integer) As Integer
    If n < lo Then
        Return lo
    End If
    If n > hi Then
        Return hi
    End If
    Return n
End Function

Function SnapNum(n As Integer) As Integer
    If GuiIsChecked(12) Then
        Return Int((n + 5) / 10) * 10
    End If
    Return n
End Function

Function NumText(n As Integer) As String
    Return Mid$(Str$(n), 2)
End Function

Function ReadUnsigned(s As String) As Integer
    If Len(s) = 0 Or Len(s) > 4 Then
        Throw "Enter a number from 0 to 9999"
    End If
    Dim j As Integer = 1
    While j <= Len(s)
        If Instr("0123456789", Mid$(s, j, 1)) = 0 Then
            Throw "Only digits are allowed"
        End If
        j = j + 1
    Wend
    Return Val(s)
End Function

Function ToolKind(n As Integer) As String
    If n = 1 Then
        Return "Button"
    End If
    If n = 2 Then
        Return "Label"
    End If
    If n = 3 Then
        Return "TextBox"
    End If
    If n = 4 Then
        Return "CheckBox"
    End If
    If n = 5 Then
        Return "ComboBox"
    End If
    If n = 6 Then
        Return "ListBox"
    End If
    If n = 7 Then
        Return "GroupBox"
    End If
    Return ""
End Function

Sub ShowProperties()
    If picked < 0 Then
        GuiSetText(21, "No selection")
        GuiSetText(23, "")
        GuiSetText(25, "")
        GuiSetText(27, "")
        GuiSetText(29, "")
        GuiSetText(31, "")
        GuiSetText(34, "")
        GuiControlSetEnabled(34, False)
        Return
    End If

    GuiSetText(21, itemKind(picked) + " #" + NumText(itemId(picked)))
    GuiSetText(23, itemText(picked))
    GuiSetText(25, NumText(itemX(picked)))
    GuiSetText(27, NumText(itemY(picked)))
    GuiSetText(29, NumText(itemW(picked)))
    GuiSetText(31, NumText(itemH(picked)))
    GuiSetText(34, itemAction(picked))
    GuiControlSetEnabled(34, itemKind(picked) = "Button")
End Sub

Sub RenderItem(idx As Integer)
    Dim x As Integer = surfaceX + itemX(idx)
    Dim y As Integer = surfaceY + itemY(idx)
    Dim w As Integer = itemW(idx)
    Dim h As Integer = itemH(idx)
    Dim k As String = itemKind(idx)

    If k = "Label" Then
        GuiCanvasText(5, x + 3, y + 4, itemText(idx), 0)
    Else
        Dim shade As Double = 16777215
        If k = "Button" Then
            shade = 15132390
        End If
        GuiCanvasRect(5, x, y, w, h, shade, True)
        GuiCanvasRect(5, x, y, w, h, 8421504, False)

        If k = "CheckBox" Then
            GuiCanvasRect(5, x + 4, y + 4, 13, 13, 4210752, False)
            GuiCanvasText(5, x + 23, y + 3, itemText(idx), 0)
        Else
            GuiCanvasText(5, x + 5, y + 4, itemText(idx), 0)
        End If

        If k = "ComboBox" Then
            GuiCanvasText(5, x + w - 16, y + 4, "v", 0)
        End If
    End If
End Sub

Sub RenderDesigner()
    GuiCanvasClear(5, 15790320)
    GuiCanvasText(5, surfaceX, 12, "Form preview - 540 x 420", 0)
    GuiCanvasRect(5, surfaceX, surfaceY, formW, formH, 16777215, True)

    If GuiIsChecked(12) Then
        Dim gx As Integer = 20
        While gx < formW
            GuiCanvasLine(5, surfaceX + gx, surfaceY, surfaceX + gx, surfaceY + formH, 15132390, 1)
            gx = gx + 20
        Wend

        Dim gy As Integer = 20
        While gy < formH
            GuiCanvasLine(5, surfaceX, surfaceY + gy, surfaceX + formW, surfaceY + gy, 15132390, 1)
            gy = gy + 20
        Wend
    End If

    GuiCanvasRect(5, surfaceX, surfaceY, formW, formH, 8421504, False)

    Dim idx As Integer = 0
    While idx < itemCount
        Call RenderItem(idx)
        idx = idx + 1
    Wend

    If picked >= 0 Then
        Dim sx As Integer = surfaceX + itemX(picked)
        Dim sy As Integer = surfaceY + itemY(picked)
        Dim sw As Integer = itemW(picked)
        Dim sh As Integer = itemH(picked)

        GuiCanvasRect(5, sx - 2, sy - 2, sw + 4, sh + 4, 255, False)
        GuiCanvasRect(5, sx + sw - 4, sy + sh - 4, 8, 8, 255, True)
    End If
End Sub

Function HitItem(px As Integer, py As Integer) As Integer
    Dim idx As Integer = itemCount - 1

    While idx >= 0
        If px >= itemX(idx) And px <= itemX(idx) + itemW(idx) Then
            If py >= itemY(idx) And py <= itemY(idx) + itemH(idx) Then
                Return idx
            End If
        End If
        idx = idx - 1
    Wend

    Return -1
End Function

Sub CreateItem(k As String, px As Integer, py As Integer)
    If itemCount >= 64 Or nextId >= 32767 Then
        GuiSetText(17, "Maximum 64 controls")
        Return
    End If

    picked = itemCount
    itemCount = itemCount + 1

    itemKind(picked) = k
    itemText(picked) = k
    itemAction(picked) = ""
    itemId(picked) = nextId
    nextId = nextId + 1

    itemW(picked) = 120
    itemH(picked) = 30

    If k = "TextBox" Or k = "ComboBox" Or k = "ListBox" Then
        itemText(picked) = ""
    End If

    If k = "ListBox" Or k = "GroupBox" Then
        itemH(picked) = 90
    End If

    itemX(picked) = ClampNum(SnapNum(px), 0, formW - itemW(picked))
    itemY(picked) = ClampNum(SnapNum(py), 0, formH - itemH(picked))

    GuiSelectItem(11, 0)
    Call RecordHistory()
    Call ShowProperties()
    Call RenderDesigner()
End Sub

Sub DesignerDown()
    If GuiEventButton() <> 1 Then
        Return
    End If

    Call FinishDrag()

    Dim px As Integer = GuiEventX() - surfaceX
    Dim py As Integer = GuiEventY() - surfaceY
    Dim k As String = ToolKind(GuiSelectedIndex(11))

    If k <> "" Then
        If px >= 0 And px < formW And py >= 0 And py < formH Then
            Call CreateItem(k, px, py)
        End If
        Return
    End If

    If picked >= 0 Then
        If Abs(px - itemX(picked) - itemW(picked)) <= 6 And Abs(py - itemY(picked) - itemH(picked)) <= 6 Then
            dragMode = 2
        End If
    End If

    If dragMode <> 2 Then
        picked = HitItem(px, py)
        If picked >= 0 Then
            dragMode = 1
        End If
    End If

    If picked >= 0 Then
        startX = px
        startY = py
        baseX = itemX(picked)
        baseY = itemY(picked)
        baseW = itemW(picked)
        baseH = itemH(picked)
    End If

    Call ShowProperties()
    Call RenderDesigner()
End Sub

Sub DragTo(px As Integer, py As Integer)
    If picked < 0 Or dragMode = 0 Then
        Return
    End If

    If dragMode = 1 Then
        itemX(picked) = ClampNum(SnapNum(baseX + px - startX), 0, formW - itemW(picked))
        itemY(picked) = ClampNum(SnapNum(baseY + py - startY), 0, formH - itemH(picked))
    Else
        itemW(picked) = ClampNum(SnapNum(baseW + px - startX), 30, formW - itemX(picked))
        itemH(picked) = ClampNum(SnapNum(baseH + py - startY), 24, formH - itemY(picked))
    End If

    Call RenderDesigner()
End Sub

Sub DesignerMove()
    If dragMode = 0 Then
        Return
    End If
    If GuiEventButtons() = 1 Then
        Call DragTo(GuiEventX() - surfaceX, GuiEventY() - surfaceY)
    Else
        Call FinishDrag()
        Call ShowProperties()
    End If
End Sub

Sub DesignerUp()
    If GuiEventButton() = 1 And dragMode <> 0 Then
        Call DragTo(GuiEventX() - surfaceX, GuiEventY() - surfaceY)
        Call FinishDrag()
        Call ShowProperties()
    End If
End Sub

Sub ApplyProperties()
    If picked < 0 Then
        Return
    End If

    Try
        Dim nx As Integer = ReadUnsigned(GuiGetText(25))
        Dim ny As Integer = ReadUnsigned(GuiGetText(27))
        Dim nw As Integer = ReadUnsigned(GuiGetText(29))
        Dim nh As Integer = ReadUnsigned(GuiGetText(31))
        Dim caption As String = GuiGetText(23)
        Dim messageText As String = ""
        If itemKind(picked) = "Button" Then
            messageText = GuiGetText(34)
        End If
        Call CheckProjectText(caption)
        Call CheckProjectText(messageText)

        If nw < 30 Or nh < 24 Or nx + nw > formW Or ny + nh > formH Then
            Throw "Control bounds outside form"
        End If

        If Len(caption) > 100 Then
            Throw "Text is too long"
        End If

        itemX(picked) = nx
        itemY(picked) = ny
        itemW(picked) = nw
        itemH(picked) = nh
        itemText(picked) = caption
        itemAction(picked) = messageText
        Call RecordHistory()

        GuiSetText(17, "Properties applied")

        Call ShowProperties()
        Call RenderDesigner()
    Catch problem As String
        Dim answer As Integer = GuiMessageBox("Invalid properties", problem, "OK")
    End Try
End Sub

Sub DeleteItem()
    If picked < 0 Then
        Return
    End If

    Dim idx As Integer = picked

    While idx < itemCount - 1
        itemKind(idx) = itemKind(idx + 1)
        itemText(idx) = itemText(idx + 1)
        itemAction(idx) = itemAction(idx + 1)
        itemX(idx) = itemX(idx + 1)
        itemY(idx) = itemY(idx + 1)
        itemW(idx) = itemW(idx + 1)
        itemH(idx) = itemH(idx + 1)
        itemId(idx) = itemId(idx + 1)
        idx = idx + 1
    Wend

    itemCount = itemCount - 1
    picked = -1
    dragMode = 0
    Call RecordHistory()

    Call ShowProperties()
    Call RenderDesigner()
End Sub

Sub DuplicateItem()
    If picked < 0 Or itemCount >= 64 Or nextId >= 32767 Then
        Return
    End If

    Dim src As Integer = picked
    Dim dst As Integer = itemCount

    itemKind(dst) = itemKind(src)
    itemText(dst) = itemText(src)
    itemAction(dst) = itemAction(src)
    itemW(dst) = itemW(src)
    itemH(dst) = itemH(src)
    itemX(dst) = ClampNum(itemX(src) + 10, 0, formW - itemW(dst))
    itemY(dst) = ClampNum(itemY(src) + 10, 0, formH - itemH(dst))
    itemId(dst) = nextId

    nextId = nextId + 1
    itemCount = itemCount + 1
    picked = dst
    Call RecordHistory()

    Call ShowProperties()
    Call RenderDesigner()
End Sub

Sub DesignerKey()
    If GuiEventKey() = 46 Then
        Call DeleteItem()
    End If
    If GuiEventKey() = 27 Then
        Call FinishDrag()
        picked = -1
        dragMode = 0
        Call ShowProperties()
        Call RenderDesigner()
    End If
End Sub

Sub GridChanged()
    Call RenderDesigner()
End Sub

Sub PreviewForm()
    If GuiWindowIsOpen(2) Then
        Return
    End If

    GuiWindowOpen(2, "Generated Form", 580, 480)

    Dim idx As Integer = 0
    While idx < itemCount
        GuiAddControl(itemKind(idx), itemId(idx), itemText(idx), itemX(idx), itemY(idx), itemW(idx), itemH(idx))
        If itemKind(idx) = "Button" And itemAction(idx) <> "" Then
            GuiAddHandler(itemId(idx), "Click", AddressOf PreviewButtonClick)
        End If
        If itemKind(idx) = "ComboBox" Or itemKind(idx) = "ListBox" Then
            If itemText(idx) <> "" Then
                GuiAddItem(itemId(idx), itemText(idx))
                GuiSelectItem(itemId(idx), 0)
            End If
        End If
        idx = idx + 1
    Wend

    GuiWindowModal(2, 1)
End Sub

' Convert arbitrary text into a valid BASIC expression.
Function SourceText(s As String) As String
    Dim q As String = Chr$(34)
    Dim resultText As String = q
    Dim idx As Integer = 1

    While idx <= Len(s)
        Dim ch As String = Mid$(s, idx, 1)
        If ch = q Then
            resultText = resultText + q + " + Chr$(34) + " + q
        Else
            If ch = Chr$(13) Then
                resultText = resultText + q + " + Chr$(13) + " + q
            Else
                If ch = Chr$(10) Then
                    resultText = resultText + q + " + Chr$(10) + " + q
                Else
                    resultText = resultText + ch
                End If
            End If
        End If
        idx = idx + 1
    Wend

    Return resultText + q
End Function

Function ControlSource(idx As Integer) As String
    Dim codeLine As String = "GuiAddControl(" + SourceText(itemKind(idx))
    codeLine = codeLine + ", " + NumText(itemId(idx))
    codeLine = codeLine + ", " + SourceText(itemText(idx))
    codeLine = codeLine + ", " + NumText(itemX(idx))
    codeLine = codeLine + ", " + NumText(itemY(idx))
    codeLine = codeLine + ", " + NumText(itemW(idx))
    codeLine = codeLine + ", " + NumText(itemH(idx)) + ")"
    Return codeLine
End Function

Sub ExportForm()
    Dim filePath As String = GuiSaveFileDialog("Export BASIC source (.bas)", "*.bas")
    If filePath = "" Then
        Return
    End If

    Dim opened As Boolean = False

    Try
        Open filePath For Output As #1
        opened = True

        Call ExportHandlers()
        Print #1, "GuiWindowOpen(1, " + SourceText("Generated Form") + ", 580, 480)"

        Dim idx As Integer = 0
        While idx < itemCount
            Print #1, ControlSource(idx)
            If itemKind(idx) = "Button" And itemAction(idx) <> "" Then
                Print #1, "GuiAddHandler(" + NumText(itemId(idx)) + ", " + SourceText("Click") + ", AddressOf Click" + NumText(itemId(idx)) + ")"
            End If
            If itemKind(idx) = "ComboBox" Or itemKind(idx) = "ListBox" Then
                If itemText(idx) <> "" Then
                    Print #1, "GuiAddItem(" + NumText(itemId(idx)) + ", " + SourceText(itemText(idx)) + ")"
                    Print #1, "GuiSelectItem(" + NumText(itemId(idx)) + ", 0)"
                End If
            End If
            idx = idx + 1
        Wend

        Print #1, "GuiRun()"
        Close #1
        opened = False

        GuiSetText(17, "Export completed")
        Print "Exported: "; filePath
    Catch problem As String
        If opened Then
            Close #1
        End If
        Dim answer As Integer = GuiMessageBox("Export failed", problem, "OK")
    End Try
End Sub

' Project file and history helpers
Sub CheckProjectText(s As String)
    If Len(s) > 100 Then
        Throw "Text is too long"
    End If
    If Instr(s, Chr$(0)) > 0 Or Instr(s, Chr$(10)) > 0 Or Instr(s, Chr$(13)) > 0 Then
        Throw "Project text must be a single line"
    End If
End Sub

Function PackField(s As String) As String
    Return NumText(Len(s)) + ":" + s
End Function

Function SnapshotText() As String
    Dim resultText As String = PackField(NumText(itemCount))
    resultText = resultText + PackField(NumText(nextId))
    resultText = resultText + PackField(NumText(picked + 1))
    Dim idx As Integer = 0
    While idx < itemCount
        resultText = resultText + PackField(itemKind(idx))
        resultText = resultText + PackField(itemText(idx))
        resultText = resultText + PackField(itemAction(idx))
        resultText = resultText + PackField(NumText(itemId(idx)))
        resultText = resultText + PackField(NumText(itemX(idx)))
        resultText = resultText + PackField(NumText(itemY(idx)))
        resultText = resultText + PackField(NumText(itemW(idx)))
        resultText = resultText + PackField(NumText(itemH(idx)))
        idx = idx + 1
    Wend
    Return resultText
End Function

Function ReadPacked() As String
    Dim sep As Integer = Instr(decodePos, decodeText, ":")
    If sep <= decodePos Or sep - decodePos > 3 Then
        Throw "Invalid project field"
    End If
    Dim countChars As Integer = ReadUnsigned(Mid$(decodeText, decodePos, sep - decodePos))
    If countChars > 100 Or sep + countChars > Len(decodeText) Then
        Throw "Truncated project field"
    End If
    decodePos = sep + countChars + 1
    Return Mid$(decodeText, sep + 1, countChars)
End Function

Function ReadProjectNum(lo As Integer, hi As Integer) As Integer
    Dim s As String = ReadPacked()
    If Len(s) = 0 Or Len(s) > 5 Then
        Throw "Invalid project number"
    End If
    Dim j As Integer = 1
    While j <= Len(s)
        If Instr("0123456789", Mid$(s, j, 1)) = 0 Then
            Throw "Invalid project number"
        End If
        j = j + 1
    Wend
    Dim valueNum As Double = Val(s)
    If valueNum < lo Or valueNum > hi Then
        Throw "Project number out of range"
    End If
    Return valueNum
End Function

Sub RestoreSnapshot(snapshot As String)
    If Len(snapshot) > 24000 Then
        Throw "Project too large"
    End If
    decodeText = snapshot
    decodePos = 1
    Dim newCount As Integer = ReadProjectNum(0, 64)
    Dim newNext As Integer = ReadProjectNum(1, 32767)
    Dim newPicked As Integer = ReadProjectNum(0, newCount) - 1
    Dim idx As Integer = 0
    While idx < newCount
        stageKind(idx) = ReadPacked()
        stageText(idx) = ReadPacked()
        stageAction(idx) = ReadPacked()
        If stageKind(idx) <> "Button" And stageKind(idx) <> "Label" And stageKind(idx) <> "TextBox" And stageKind(idx) <> "CheckBox" And stageKind(idx) <> "ComboBox" And stageKind(idx) <> "ListBox" And stageKind(idx) <> "GroupBox" Then
            Throw "Unsupported control kind"
        End If
        Call CheckProjectText(stageText(idx))
        Call CheckProjectText(stageAction(idx))
        If stageKind(idx) <> "Button" And stageAction(idx) <> "" Then
            Throw "Only buttons support click messages"
        End If
        stageId(idx) = ReadProjectNum(1, newNext - 1)
        stageX(idx) = ReadProjectNum(0, formW - 30)
        stageY(idx) = ReadProjectNum(0, formH - 24)
        stageW(idx) = ReadProjectNum(30, formW - stageX(idx))
        stageH(idx) = ReadProjectNum(24, formH - stageY(idx))
        Dim j As Integer = 0
        While j < idx
            If stageId(j) = stageId(idx) Then
                Throw "Duplicate control ID"
            End If
            j = j + 1
        Wend
        idx = idx + 1
    Wend
    If decodePos <> Len(decodeText) + 1 Then
        Throw "Unexpected project data"
    End If

    ' Replace current data only after complete validation.
    idx = 0
    While idx < newCount
        itemKind(idx) = stageKind(idx)
        itemText(idx) = stageText(idx)
        itemAction(idx) = stageAction(idx)
        itemId(idx) = stageId(idx)
        itemX(idx) = stageX(idx)
        itemY(idx) = stageY(idx)
        itemW(idx) = stageW(idx)
        itemH(idx) = stageH(idx)
        idx = idx + 1
    Wend
    itemCount = newCount
    nextId = newNext
    picked = newPicked
    dragMode = 0
End Sub

Sub UpdateHistoryButtons()
    GuiControlSetEnabled(40, historyPos > 0)
    GuiControlSetEnabled(41, historyPos + 1 < history.Count())
End Sub

Sub RecordHistory()
    While history.Count() > historyPos + 1
        Call history.Remove(history.Count() - 1)
    Wend
    Call history.Add(SnapshotText())
    If history.Count() > 16 Then
        Call history.Remove(0)
    End If
    historyPos = history.Count() - 1
    Call UpdateHistoryButtons()
End Sub

Sub FinishDrag()
    If dragMode <> 0 Then
        dragMode = 0
        If picked >= 0 Then
            If itemX(picked) <> baseX Or itemY(picked) <> baseY Or itemW(picked) <> baseW Or itemH(picked) <> baseH Then
                Call RecordHistory()
            End If
        End If
    End If
End Sub

Sub UndoEdit()
    Call FinishDrag()
    If historyPos <= 0 Then
        Return
    End If
    Dim snapshot As String = history.Get(historyPos - 1)
    Call RestoreSnapshot(snapshot)
    historyPos = historyPos - 1
    Call UpdateHistoryButtons()
    Call ShowProperties()
    Call RenderDesigner()
    GuiSetText(17, "Undo")
End Sub

Sub RedoEdit()
    If historyPos + 1 >= history.Count() Then
        Return
    End If
    Dim snapshot As String = history.Get(historyPos + 1)
    Call RestoreSnapshot(snapshot)
    historyPos = historyPos + 1
    Call UpdateHistoryButtons()
    Call ShowProperties()
    Call RenderDesigner()
    GuiSetText(17, "Redo")
End Sub

Sub SaveProject()
    Dim pathText As String = GuiSaveFileDialog("Save Form Project (.bwf)", "*.bwf")
    If pathText = "" Then
        Return
    End If
    Dim opened As Boolean = False
    Try
        Dim snapshot As String = SnapshotText()
        Open pathText For Output As #2
        opened = True
        Print #2, "BWF1"
        Print #2, snapshot
        Close #2
        opened = False
        GuiSetText(17, "Project saved")
    Catch problem As String
        If opened Then
            Close #2
        End If
        Dim answer As Integer = GuiMessageBox("Save failed", problem, "OK")
    End Try
End Sub

Sub LoadProject()
    Dim pathText As String = GuiOpenFileDialog("Open Form Project", "*.bwf")
    If pathText = "" Then
        Return
    End If
    Dim opened As Boolean = False
    Try
        Open pathText For Input As #2
        opened = True
        If LOF(2) > 100000 Then
            Throw "Project file too large"
        End If
        Dim headerText As String
        Dim snapshot As String
        Line Input #2, headerText
        If headerText <> "BWF1" Then
            Throw "Invalid project format"
        End If
        Line Input #2, snapshot
        If EOF(2) = 0 Then
            Throw "Unexpected extra project data"
        End If
        Close #2
        opened = False
        Call RestoreSnapshot(snapshot)
        Call RecordHistory()
        Call ShowProperties()
        Call RenderDesigner()
        GuiSetText(17, "Project loaded")
    Catch problem As String
        If opened Then
            Close #2
        End If
        Dim answer As Integer = GuiMessageBox("Load failed", problem, "OK")
    End Try
End Sub

Sub NewProject()
    Dim answer As Integer = GuiMessageBox("New form", "Clear current form?", "YESNO")
    If answer <> 6 Then
        Return
    End If
    itemCount = 0
    nextId = 1
    picked = -1
    dragMode = 0
    Call RecordHistory()
    Call ShowProperties()
    Call RenderDesigner()
    GuiSetText(17, "New form")
End Sub

Sub AlignItem()
    If picked < 0 Then
        Return
    End If
    Dim mode As Integer = GuiSelectedIndex(36)
    If mode = 0 Then
        itemX(picked) = 0
    End If
    If mode = 1 Then
        itemX(picked) = formW - itemW(picked)
    End If
    If mode = 2 Then
        itemY(picked) = 0
    End If
    If mode = 3 Then
        itemY(picked) = formH - itemH(picked)
    End If
    If mode = 4 Then
        itemX(picked) = Int((formW - itemW(picked)) / 2)
    End If
    If mode = 5 Then
        itemY(picked) = Int((formH - itemH(picked)) / 2)
    End If
    Call RecordHistory()
    Call ShowProperties()
    Call RenderDesigner()
End Sub

Sub PreviewButtonClick()
    Dim clickedId As Integer = GuiEventControl()
    Dim idx As Integer = 0
    While idx < itemCount
        If itemId(idx) = clickedId And itemKind(idx) = "Button" Then
            If itemAction(idx) <> "" Then
                Dim answer As Integer = GuiMessageBox("Button", itemAction(idx), "OK")
            End If
            Return
        End If
        idx = idx + 1
    Wend
End Sub

Sub ExportHandlers()
    Dim idx As Integer = 0
    While idx < itemCount
        If itemKind(idx) = "Button" And itemAction(idx) <> "" Then
            Print #1, "Sub Click" + NumText(itemId(idx)) + "()"
            Print #1, "    Dim answer As Integer = GuiMessageBox(" + SourceText("Button") + ", " + SourceText(itemAction(idx)) + ", " + SourceText("OK") + ")"
            Print #1, "End Sub"
            Print #1,
        End If
        idx = idx + 1
    Wend
End Sub

Function BuildSource() As String
    Dim nl As String = Chr$(13) + Chr$(10)
    Dim codeText As String = ""
    Dim idx As Integer = 0
    While idx < itemCount
        If itemKind(idx) = "Button" And itemAction(idx) <> "" Then
            codeText = codeText + "Sub Click" + NumText(itemId(idx)) + "()" + nl
            codeText = codeText + "    Dim answer As Integer = GuiMessageBox(" + SourceText("Button") + ", " + SourceText(itemAction(idx)) + ", " + SourceText("OK") + ")" + nl
            codeText = codeText + "End Sub" + nl + nl
        End If
        idx = idx + 1
    Wend

    codeText = codeText + "GuiWindowOpen(1, " + SourceText("Generated Form") + ", 580, 480)" + nl
    idx = 0
    While idx < itemCount
        codeText = codeText + ControlSource(idx) + nl
        If itemKind(idx) = "Button" And itemAction(idx) <> "" Then
            codeText = codeText + "GuiAddHandler(" + NumText(itemId(idx)) + ", " + SourceText("Click") + ", AddressOf Click" + NumText(itemId(idx)) + ")" + nl
        End If
        If itemKind(idx) = "ComboBox" Or itemKind(idx) = "ListBox" Then
            If itemText(idx) <> "" Then
                codeText = codeText + "GuiAddItem(" + NumText(itemId(idx)) + ", " + SourceText(itemText(idx)) + ")" + nl
                codeText = codeText + "GuiSelectItem(" + NumText(itemId(idx)) + ", 0)" + nl
            End If
        End If
        idx = idx + 1
    Wend
    Return codeText + "GuiRun()" + nl
End Function

Function EditorCanReplace() As Boolean
    If GuiGetText(3) = editorSaved Then
        Return True
    End If
    Dim reply As Integer = GuiMessageBox("Unsaved source", "Discard unsaved changes?", "YESNO")
    Return reply = 6
End Function

Sub EditorStatus()
    GuiSetText(4, GuiEditorPosition(3))
End Sub

Sub EditorColor()
    Try
        GuiBasicHighlight(3)
        Call EditorStatus()
    Catch problem As String
        GuiSetText(4, problem)
    End Try
End Sub

Sub EditorGenerate()
    If Not EditorCanReplace() Then
        Return
    End If
    GuiSetText(3, BuildSource())
    editorPath = ""
    editorSaved = ""
    GuiWindowSetTitle(3, "Code editor - New source")
    Call EditorColor()
End Sub

Sub EditorOpenFile()
    If Not EditorCanReplace() Then
        Return
    End If
    Try
        Dim pathText As String = GuiOpenFileDialog("Open BASIC source", "*.bas")
        If pathText = "" Then
            Return
        End If
        Dim sourceTextValue As String = StudioReadSource(pathText)
        GuiSetText(3, sourceTextValue)
        editorPath = pathText
        editorSaved = GuiGetText(3)
        GuiWindowSetTitle(3, "Code editor - " + editorPath)
        Call EditorColor()
    Catch problem As String
        Dim reply As Integer = GuiMessageBox("Open failed", problem, "OK")
    End Try
End Sub

Sub EditorSaveTo(pathText As String)
    Try
        Dim sourceTextValue As String = GuiGetText(3)
        StudioWriteSource(pathText, sourceTextValue)
        editorPath = pathText
        editorSaved = sourceTextValue
        GuiWindowSetTitle(3, "Code editor - " + editorPath)
        GuiSetText(4, "Saved")
    Catch problem As String
        Dim reply As Integer = GuiMessageBox("Save failed", problem, "OK")
    End Try
End Sub

Sub EditorSaveAs()
    Try
        Dim pathText As String = GuiSaveFileDialog("Save BASIC source (.bas)", "*.bas")
        If pathText <> "" Then
            Call EditorSaveTo(pathText)
        End If
    Catch problem As String
        Dim reply As Integer = GuiMessageBox("Save failed", problem, "OK")
    End Try
End Sub

Sub EditorSave()
    If editorPath = "" Then
        Call EditorSaveAs()
    Else
        Call EditorSaveTo(editorPath)
    End If
End Sub

Function EditorReady() As Boolean
    If editorPath = "" Or GuiGetText(3) <> editorSaved Then
        Dim reply As Integer = GuiMessageBox("Save required", "Save source before checking or running.", "OK")
        Return False
    End If
    Return True
End Function

Sub EditorCheck()
    If Not EditorReady() Then
        Return
    End If
    Try
        Dim diagnostic As String = StudioCheckFile(editorPath)
        If diagnostic = "" Then
            GuiSetText(4, "Compile OK")
        Else
            GuiSetText(4, diagnostic)
            Dim reply As Integer = GuiMessageBox("Compile error", diagnostic, "OK")
        End If
    Catch problem As String
        Dim reply As Integer = GuiMessageBox("Check failed", problem, "OK")
    End Try
End Sub

Sub EditorRun()
    If Not EditorReady() Then
        Return
    End If
    Try
        Dim pid As Double = StudioRunFile(editorPath)
        GuiSetText(4, "Started separate process: " + Str$(pid))
    Catch problem As String
        Dim reply As Integer = GuiMessageBox("Run failed", problem, "OK")
    End Try
End Sub

Sub EditorClose()
    If EditorCanReplace() Then
        GuiWindowEndModal(3, 1)
    End If
End Sub

Sub OpenCodeEditor()
    If GuiWindowIsOpen(3) Then
        Return
    End If
    GuiWindowOpen(3, "Code editor - New source", 1000, 680)

    GuiAddControl("Panel", 1, "", 0, 0, 980, 48)
    GuiControlDock(1, "Top")
    GuiAddChild(1, "Button", 11, "Generate", 6, 8, 90, 30)
    GuiAddChild(1, "Button", 12, "Open", 102, 8, 76, 30)
    GuiAddChild(1, "Button", 13, "Save", 184, 8, 76, 30)
    GuiAddChild(1, "Button", 14, "Save As", 266, 8, 84, 30)
    GuiAddChild(1, "Button", 15, "Highlight", 356, 8, 92, 30)
    GuiAddChild(1, "Button", 16, "Check", 454, 8, 76, 30)
    GuiAddChild(1, "Button", 17, "Run", 536, 8, 76, 30)
    GuiAddChild(1, "Button", 18, "Close", 618, 8, 76, 30)

    GuiAddControl("Label", 4, "", 0, 0, 980, 28)
    GuiControlDock(4, "Bottom")
    GuiAddControl("CodeEditor", 3, "", 0, 48, 980, 570)
    GuiControlDock(3, "Fill")
    GuiControlFont(3, "Consolas", 11, False, False, False)

    editorPath = ""
    editorSaved = ""
    GuiSetText(3, BuildSource())

    GuiAddHandler(11, "Click", AddressOf EditorGenerate)
    GuiAddHandler(12, "Click", AddressOf EditorOpenFile)
    GuiAddHandler(13, "Click", AddressOf EditorSave)
    GuiAddHandler(14, "Click", AddressOf EditorSaveAs)
    GuiAddHandler(15, "Click", AddressOf EditorColor)
    GuiAddHandler(16, "Click", AddressOf EditorCheck)
    GuiAddHandler(17, "Click", AddressOf EditorRun)
    GuiAddHandler(18, "Click", AddressOf EditorClose)
    GuiAddHandler(3, "TextChanged", AddressOf EditorStatus)

    Call EditorColor()
    GuiWindowModal(3, 1)
End Sub

GuiWindowOpen(1, "Basic-WinVM Form Studio v0.3", 1180, 720)

GuiAddControl("Panel", 1, "", 0, 0, 175, 600)
GuiControlDock(1, "Left")
GuiAddControl("Splitter", 2, "", 175, 0, 7, 600)
GuiControlDock(2, "Left")
GuiSplitterBind(2, 1, 160, 260)

GuiAddControl("Panel", 3, "", 960, 0, 220, 600)
GuiControlDock(3, "Right")
GuiAddControl("Splitter", 4, "", 953, 0, 7, 600)
GuiControlDock(4, "Right")
GuiSplitterBind(4, 3, 205, 300)

GuiAddControl("Canvas", 5, "", 182, 0, 760, 600)
GuiControlDock(5, "Fill")

' Toolbox
GuiAddChild(1, "Label", 10, "Toolbox", 10, 10, 145, 24)
GuiAddChild(1, "ListBox", 11, "", 10, 40, 145, 170)
GuiAddItem(11, "Select")
GuiAddItem(11, "Button")
GuiAddItem(11, "Label")
GuiAddItem(11, "TextBox")
GuiAddItem(11, "CheckBox")
GuiAddItem(11, "ComboBox")
GuiAddItem(11, "ListBox")
GuiAddItem(11, "GroupBox")
GuiSelectItem(11, 0)

GuiAddChild(1, "CheckBox", 12, "Snap to grid", 10, 220, 145, 25)
GuiSetChecked(12, True)

GuiAddChild(1, "Button", 13, "Preview", 10, 260, 145, 34)
GuiAddChild(1, "Button", 14, "Export BASIC", 10, 300, 145, 34)
GuiAddChild(1, "Button", 15, "Duplicate", 10, 340, 145, 34)
GuiAddChild(1, "Button", 16, "Delete", 10, 380, 145, 34)
GuiAddChild(1, "Label", 17, "Choose a tool, then click the form.", 10, 580, 145, 60)
GuiAddChild(1, "Button", 18, "Save", 10, 425, 70, 30)
GuiAddChild(1, "Button", 19, "Load", 85, 425, 70, 30)
GuiAddChild(1, "Button", 40, "Undo", 10, 462, 70, 30)
GuiAddChild(1, "Button", 41, "Redo", 85, 462, 70, 30)
GuiAddChild(1, "Button", 42, "New form", 10, 500, 145, 30)
GuiAddChild(1, "Button", 43, "Code editor", 10, 537, 145, 34)

' Property editor
GuiAddChild(3, "Label", 20, "Properties", 10, 10, 190, 24)
GuiAddChild(3, "Label", 21, "No selection", 10, 40, 190, 26)
GuiAddChild(3, "Label", 22, "Text", 10, 80, 190, 20)
GuiAddChild(3, "TextBox", 23, "", 10, 105, 190, 26)
GuiAddChild(3, "Label", 24, "X", 10, 145, 55, 20)
GuiAddChild(3, "TextBox", 25, "", 65, 142, 125, 26)
GuiAddChild(3, "Label", 26, "Y", 10, 180, 55, 20)
GuiAddChild(3, "TextBox", 27, "", 65, 177, 125, 26)
GuiAddChild(3, "Label", 28, "Width", 10, 215, 55, 20)
GuiAddChild(3, "TextBox", 29, "", 65, 212, 125, 26)
GuiAddChild(3, "Label", 30, "Height", 10, 250, 55, 20)
GuiAddChild(3, "TextBox", 31, "", 65, 247, 125, 26)
GuiAddChild(3, "Button", 32, "Apply properties", 10, 290, 190, 35)
GuiAddChild(3, "Label", 33, "Button click message", 10, 345, 190, 20)
GuiAddChild(3, "TextBox", 34, "", 10, 368, 190, 26)
GuiAddChild(3, "Label", 35, "Align to form", 10, 410, 190, 20)
GuiAddChild(3, "ComboBox", 36, "", 10, 433, 190, 160)
GuiAddItem(36, "Left")
GuiAddItem(36, "Right")
GuiAddItem(36, "Top")
GuiAddItem(36, "Bottom")
GuiAddItem(36, "Center X")
GuiAddItem(36, "Center Y")
GuiSelectItem(36, 0)
GuiAddChild(3, "Button", 37, "Align", 10, 470, 190, 32)

GuiControlFont(10, "Segoe UI", 12, True, False, False)
GuiControlFont(20, "Segoe UI", 12, True, False, False)
GuiControlFont(5, "Segoe UI", 10, False, False, False)

GuiAddHandler(5, "MouseDown", AddressOf DesignerDown)
GuiAddHandler(5, "MouseMove", AddressOf DesignerMove)
GuiAddHandler(5, "MouseUp", AddressOf DesignerUp)
GuiAddHandler(5, "KeyDown", AddressOf DesignerKey)

GuiAddHandler(12, "CheckedChanged", AddressOf GridChanged)
GuiAddHandler(13, "Click", AddressOf PreviewForm)
GuiAddHandler(14, "Click", AddressOf ExportForm)
GuiAddHandler(15, "Click", AddressOf DuplicateItem)
GuiAddHandler(16, "Click", AddressOf DeleteItem)
GuiAddHandler(32, "Click", AddressOf ApplyProperties)

GuiAddHandler(18, "Click", AddressOf SaveProject)
GuiAddHandler(19, "Click", AddressOf LoadProject)
GuiAddHandler(40, "Click", AddressOf UndoEdit)
GuiAddHandler(41, "Click", AddressOf RedoEdit)
GuiAddHandler(42, "Click", AddressOf NewProject)
GuiAddHandler(43, "Click", AddressOf OpenCodeEditor)
GuiAddHandler(37, "Click", AddressOf AlignItem)

Call RecordHistory()
Call ShowProperties()
Call RenderDesigner()

GuiRun()
