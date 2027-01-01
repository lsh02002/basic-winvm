Dim products As Dictionary = New Dictionary()

Call products.Add("Apple", 1000)
Call products.Add("Banana", 2000)

Print products.Get("Apple")
Print products.ContainsKey("Banana")

Call products.Set("Apple", 1500)

Print products.Get("Apple")