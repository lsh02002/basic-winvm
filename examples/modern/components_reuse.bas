' Reusable components: two instances of the same .bwc layout.
Sub SaveCard()
    Dim clicked As Integer = GuiEventControl()
    Dim baseId As Integer = 100
    If clicked = GuiComponentId("Contact", 500, "Submit") Then
        baseId = 500
    End If
    Dim nameText As String = GuiGetText(GuiComponentId("Contact", baseId, "Name"))
    If nameText = "" Then
        GuiSetText(GuiComponentId("Contact", baseId, "Result"), "Enter a name")
        Return
    End If
    GuiSetText(GuiComponentId("Contact", baseId, "Result"), "Saved in this card: " + nameText)
End Sub

Sub ToggleCard()
    If GuiControlExists(500) Then
        GuiRemoveControl(500)
        GuiSetText(20, "Mount second card")
    Else
        GuiComponentMount("Contact", 0, 500, 330, 10)
        GuiSetText(GuiComponentId("Contact", 500, "Header"), "Card B")
        GuiAddHandler(GuiComponentId("Contact", 500, "Submit"), "Click", AddressOf SaveCard)
        GuiSetText(20, "Remove second card")
    End If
End Sub

GuiComponentLoad("Contact", "examples/modern/contact_card.bwc")
GuiWindowOpen(1, "Reusable contact cards", 680, 340)
GuiComponentMount("Contact", 0, 100, 10, 10)
GuiComponentMount("Contact", 0, 500, 330, 10)
GuiSetText(GuiComponentId("Contact", 100, "Header"), "Card A")
GuiSetText(GuiComponentId("Contact", 500, "Header"), "Card B")
GuiAddHandler(GuiComponentId("Contact", 100, "Submit"), "Click", AddressOf SaveCard)
GuiAddHandler(GuiComponentId("Contact", 500, "Submit"), "Click", AddressOf SaveCard)
GuiAddControl("Button", 20, "Remove second card", 10, 260, 220, 34)
GuiAddHandler(20, "Click", AddressOf ToggleCard)
GuiRun()
