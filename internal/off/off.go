// Package off récupère les données nutritionnelles via l'API Open Food Facts.
// Doc : https://openfoodfacts.github.io/openfoodfacts-server/api/
package off

import (
	"encoding/json"
	"errors"
	"fmt"
	"net/http"
	"net/url"
	"regexp"
	"strconv"
	"strings"
	"sync"
	"time"
)

const (
	baseURL   = "https://world.openfoodfacts.org"
	userAgent = "FitFood/0.1 (application personnelle de suivi calorique)"
	fields    = "code,product_name,product_name_fr,brands,image_front_small_url,serving_size,serving_quantity,nutriments"
)

var (
	// ErrNotFound : le produit n'existe pas, ou n'a pas de calories renseignées.
	ErrNotFound = errors.New("Produit introuvable sur Open Food Facts")
	eanPattern  = regexp.MustCompile(`^[0-9]{8,14}$`)
)

// ValidEAN : un code-barre de 8 à 14 chiffres.
func ValidEAN(ean string) bool { return eanPattern.MatchString(ean) }

// Food est la forme renvoyée au front : seulement ce dont l'appli a besoin.
type Food struct {
	EAN          string  `json:"ean"`
	Name         string  `json:"name"`
	Brand        string  `json:"brand,omitempty"`
	Kcal100g     float64 `json:"kcal100g"`
	Image        string  `json:"image,omitempty"`
	ServingSize  string  `json:"servingSize,omitempty"`
	ServingGrams float64 `json:"servingGrams,omitempty"`
}

type product struct {
	Code            string         `json:"code"`
	ProductName     string         `json:"product_name"`
	ProductNameFr   string         `json:"product_name_fr"`
	Brands          string         `json:"brands"`
	Image           string         `json:"image_front_small_url"`
	ServingSize     string         `json:"serving_size"`
	ServingQuantity any            `json:"serving_quantity"`
	Nutriments      map[string]any `json:"nutriments"`
}

// toFood convertit un produit OFF. ok=false si aucune valeur énergétique exploitable.
func (p product) toFood() (Food, bool) {
	kcal, ok := toFloat(p.Nutriments["energy-kcal_100g"])
	if !ok {
		// Certains produits n'ont que l'énergie en kJ.
		if kj, okKJ := toFloat(p.Nutriments["energy_100g"]); okKJ {
			kcal, ok = kj/4.184, true
		}
	}
	if !ok {
		return Food{}, false
	}
	name := strings.TrimSpace(p.ProductNameFr)
	if name == "" {
		name = strings.TrimSpace(p.ProductName)
	}
	if name == "" {
		name = "Produit " + p.Code
	}
	brand, _, _ := strings.Cut(p.Brands, ",")
	serving, _ := toFloat(p.ServingQuantity)
	return Food{
		EAN:          p.Code,
		Name:         name,
		Brand:        strings.TrimSpace(brand),
		Kcal100g:     round1(kcal),
		Image:        p.Image,
		ServingSize:  p.ServingSize,
		ServingGrams: serving,
	}, true
}

// Client interroge Open Food Facts et garde en mémoire les produits trouvés par code-barre.
type Client struct {
	http  *http.Client
	mu    sync.RWMutex
	cache map[string]Food
}

func New() *Client {
	return &Client{
		http:  &http.Client{Timeout: 10 * time.Second},
		cache: map[string]Food{},
	}
}

func (c *Client) get(rawURL string, out any) error {
	req, err := http.NewRequest(http.MethodGet, rawURL, nil)
	if err != nil {
		return err
	}
	req.Header.Set("User-Agent", userAgent)
	req.Header.Set("Accept", "application/json")
	resp, err := c.http.Do(req)
	if err != nil {
		return fmt.Errorf("open food facts injoignable : %w", err)
	}
	defer resp.Body.Close()
	if resp.StatusCode == http.StatusNotFound {
		return ErrNotFound
	}
	if resp.StatusCode != http.StatusOK {
		return fmt.Errorf("open food facts a répondu %d", resp.StatusCode)
	}
	return json.NewDecoder(resp.Body).Decode(out)
}

// ByEAN cherche un produit par code-barre (avec cache mémoire).
func (c *Client) ByEAN(ean string) (Food, error) {
	c.mu.RLock()
	f, ok := c.cache[ean]
	c.mu.RUnlock()
	if ok {
		return f, nil
	}

	var body struct {
		Status  int     `json:"status"`
		Product product `json:"product"`
	}
	u := fmt.Sprintf("%s/api/v2/product/%s?fields=%s", baseURL, url.PathEscape(ean), fields)
	if err := c.get(u, &body); err != nil {
		return Food{}, err
	}
	if body.Status != 1 {
		return Food{}, ErrNotFound
	}
	if body.Product.Code == "" {
		body.Product.Code = ean
	}
	f, ok = body.Product.toFood()
	if !ok {
		return Food{}, fmt.Errorf("%w (pas de calories renseignées)", ErrNotFound)
	}
	c.mu.Lock()
	c.cache[ean] = f
	c.mu.Unlock()
	return f, nil
}

// Search cherche des produits par nom.
func (c *Client) Search(q string) ([]Food, error) {
	params := url.Values{
		"search_terms":  {q},
		"search_simple": {"1"},
		"action":        {"process"},
		"json":          {"1"},
		"page_size":     {"20"},
		"lc":            {"fr"},
		"fields":        {fields},
	}
	var body struct {
		Products []product `json:"products"`
	}
	if err := c.get(baseURL+"/cgi/search.pl?"+params.Encode(), &body); err != nil {
		return nil, err
	}
	foods := make([]Food, 0, len(body.Products))
	for _, p := range body.Products {
		if f, ok := p.toFood(); ok {
			foods = append(foods, f)
		}
	}
	return foods, nil
}

func toFloat(v any) (float64, bool) {
	switch x := v.(type) {
	case float64:
		return x, true
	case string:
		f, err := strconv.ParseFloat(strings.ReplaceAll(strings.TrimSpace(x), ",", "."), 64)
		return f, err == nil
	case json.Number:
		f, err := x.Float64()
		return f, err == nil
	}
	return 0, false
}

func round1(f float64) float64 {
	return float64(int64(f*10+0.5)) / 10
}
