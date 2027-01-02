Import "winforms.bas"


Sub RefreshGrid()

    DbGridQuery(10, "SELECT id, name, quantity FROM products ORDER BY id")

End Sub


Sub SearchClick()

    Dim keyword As String = GuiGetText(2)

    DbGridQuery(10, "SELECT id, name, quantity FROM products WHERE name LIKE ? ORDER BY id", "%" + keyword + "%")

End Sub


Sub AddProductClick()

    Dim productName As String = GuiGetText(4)

    If productName = "" Then

        Dim messageResult As Integer = GuiMessageBox("Error", "Enter product name", "ERROR")

        Return

    End If

    DbExecute("INSERT INTO products (name, quantity) VALUES (?, ?)", productName, 0)

    GuiSetText(4, "")

    Call RefreshGrid()

End Sub


Sub GridChanged()

    Dim selectedRow As Integer = GuiGridSelectedRow(10)

    If selectedRow >= 0 Then

        GuiSetText(1, GuiGridGetCell(10, selectedRow, 1))

    End If

End Sub


Sub FormClosedHandler()

    DbClose()

    Print "Database closed"

End Sub


DbOpen("inventory-demo.db")

DbExecute("CREATE TABLE IF NOT EXISTS products (id INTEGER PRIMARY KEY, name TEXT NOT NULL, quantity INTEGER NOT NULL)")

DbExecute("INSERT OR IGNORE INTO products VALUES (?, ?, ?)", 1, "Keyboard", 120)

DbExecute("INSERT OR IGNORE INTO products VALUES (?, ?, ?)", 2, "Mouse", 85)

DbExecute("INSERT OR IGNORE INTO products VALUES (?, ?, ?)", 3, "Monitor", 24)


Dim MainForm As WinForms.Form = New WinForms.Form()

MainForm.Title = "Basic WinVM Inventory"
MainForm.Width = 800
MainForm.Height = 550

Call MainForm.Show()


Call MainForm.AddControl("Label", 1, "Inventory Management", 20, 20, 400, 30)

Call MainForm.AddControl("TextBox", 2, "", 20, 70, 280, 30)

Call MainForm.AddControl("Button", 3, "Search", 310, 70, 100, 30)

Call MainForm.AddControl("TextBox", 4, "", 20, 120, 280, 30)

Call MainForm.AddControl("Button", 5, "Add Product", 310, 120, 100, 30)

Call MainForm.AddControl("Button", 6, "Refresh", 420, 120, 100, 30)

Call MainForm.AddControl("DataGrid", 10, "", 20, 180, 730, 300)


GuiAddHandler(3, "Click", AddressOf SearchClick)

GuiAddHandler(5, "Click", AddressOf AddProductClick)

GuiAddHandler(6, "Click", AddressOf RefreshGrid)

GuiAddHandler(10, "SelectionChanged", AddressOf GridChanged)

GuiAddHandler(0, "FormClosed", AddressOf FormClosedHandler)


Call RefreshGrid()

Call MainForm.Run()

Print "Application finished"
