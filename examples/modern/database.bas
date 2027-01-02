Print "=== DATABASE TEST ==="

DbOpen(":memory:")

DbExecute("CREATE TABLE products (id INTEGER PRIMARY KEY, name TEXT, quantity INTEGER)")

DbExecute("INSERT INTO products VALUES (?, ?, ?)", 1, "Keyboard", 120)
DbExecute("INSERT INTO products VALUES (?, ?, ?)", 2, "Mouse", 85)
DbExecute("INSERT INTO products VALUES (?, ?, ?)", 3, "Monitor", 24)

Print "=== SELECT TEST ==="

DbQuery("SELECT * FROM products ORDER BY id")

Print DbRowCount()
Print DbColumnCount()
Print DbColumnName(1)

For rowIndex = 0 To DbRowCount() - 1
    Print DbGet(rowIndex, 0)
    Print DbGet(rowIndex, 1)
    Print DbGet(rowIndex, 2)
Next rowIndex


Print "=== UPDATE TEST ==="

DbExecute("UPDATE products SET quantity = ? WHERE id = ?", 150, 1)

Print DbAffectedRows()

DbQuery("SELECT quantity FROM products WHERE id = ?", 1)

Print DbGet(0, 0)


Print "=== TRANSACTION TEST ==="

DbBegin()

DbExecute("INSERT INTO products VALUES (?, ?, ?)", 4, "USB", 300)

DbRollback()

DbQuery("SELECT COUNT(*) FROM products")

Print DbGet(0, 0)


Print "=== COMMIT TEST ==="

DbBegin()

DbExecute("INSERT INTO products VALUES (?, ?, ?)", 5, "Printer", 10)

DbCommit()

DbQuery("SELECT COUNT(*) FROM products")

Print DbGet(0, 0)


Print "=== NULL TEST ==="

DbQuery("SELECT NULL")

Print DbIsNull(0, 0)


Print "=== PARAMETER TEST ==="

DbQuery("SELECT ?", "O'Brien")

Print DbGet(0, 0)


DbClose()

Print "Database closed"
