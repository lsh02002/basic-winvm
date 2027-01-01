Print "=== LIST TEST ==="

Dim items As List = New List()

Call items.Add("Apple")
Call items.Add("Banana")
Call items.Add("Orange")

Print items.Count()
Print items.Get(0)
Print items.Contains("Banana")

Call items.Insert(1, "Grape")
Print items.Get(1)

Call items.Set(0, "Peach")
Print items.Get(0)

Call items.Remove(0)
Print items.Count()

Print "=== DICTIONARY TEST ==="

Dim prices As Dictionary = New Dictionary()

Call prices.Add("Apple", 1000)
Call prices.Add("Banana", 2000)

Print prices.Count()
Print prices.Get("Apple")

Call prices.Set("Apple", 1500)
Print prices.Get("Apple")

Print prices.ContainsKey("Banana")

Print "=== EXCEPTION TEST ==="

Try
    Print prices.Get("Unknown")
Catch message As String
    Print message
Finally
    Print "Finished"
End Try

Call items.Clear()
Call prices.Clear()

Print items.Count()
Print prices.Count()