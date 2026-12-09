package off

import "testing"

func TestToFood(t *testing.T) {
	cases := []struct {
		name string
		p    product
		want Food
		ok   bool
	}{
		{
			name: "kcal et nom français",
			p: product{Code: "123", ProductName: "Yogurt", ProductNameFr: " Yaourt ", Brands: "Marque, Autre",
				ServingQuantity: "125", Nutriments: map[string]any{"energy-kcal_100g": 61.25}},
			want: Food{EAN: "123", Name: "Yaourt", Brand: "Marque", Kcal100g: 61.3, ServingGrams: 125},
			ok:   true,
		},
		{
			name: "seulement des kJ, virgule décimale",
			p:    product{Code: "456", Nutriments: map[string]any{"energy_100g": "418,4"}},
			want: Food{EAN: "456", Name: "Produit 456", Kcal100g: 100},
			ok:   true,
		},
		{
			name: "aucune énergie",
			p:    product{Code: "789", Nutriments: map[string]any{}},
			ok:   false,
		},
	}
	for _, c := range cases {
		got, ok := c.p.toFood()
		if ok != c.ok || got != c.want {
			t.Errorf("%s : %+v, %v ; attendu %+v, %v", c.name, got, ok, c.want, c.ok)
		}
	}
}

func TestValidEAN(t *testing.T) {
	for ean, want := range map[string]bool{"3017620422003": true, "1234567": false, "12345678a": false, "../12345678": false} {
		if ValidEAN(ean) != want {
			t.Errorf("ValidEAN(%q) != %v", ean, want)
		}
	}
}
