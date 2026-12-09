package googlehealth

import (
	"bytes"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"sort"
	"strconv"
	"strings"
	"time"
)

// Types de données caloriques lus sur Google Health.
const (
	TotalCalories      = "total-calories"
	ActiveEnergyBurned = "active-energy-burned"
)

type civilDate struct {
	Year  int `json:"year"`
	Month int `json:"month"`
	Day   int `json:"day"`
}

func toCivil(t time.Time) map[string]civilDate {
	return map[string]civilDate{"date": {t.Year(), int(t.Month()), t.Day()}}
}

// DailyKcal lit la valeur d'un type de donnée calorique pour une journée.
// Renvoie nil si Google n'a pas de donnée pour ce jour.
func (g *Client) DailyKcal(uid, dataType string, day time.Time) (*float64, error) {
	tok, err := g.AccessToken(uid)
	if err != nil {
		return nil, err
	}
	reqBody, _ := json.Marshal(map[string]any{
		"range": map[string]any{
			"start": toCivil(day),
			"end":   toCivil(day.AddDate(0, 0, 1)),
		},
		"windowSizeDays": 1,
	})
	u := fmt.Sprintf("%s/users/me/dataTypes/%s/dataPoints:dailyRollUp", healthURL, dataType)
	req, err := http.NewRequest(http.MethodPost, u, bytes.NewReader(reqBody))
	if err != nil {
		return nil, err
	}
	req.Header.Set("Authorization", "Bearer "+tok)
	req.Header.Set("Content-Type", "application/json")
	resp, err := g.http.Do(req)
	if err != nil {
		return nil, err
	}
	defer resp.Body.Close()
	raw, _ := io.ReadAll(io.LimitReader(resp.Body, 1<<20))
	if resp.StatusCode == http.StatusUnauthorized {
		g.mu.Lock()
		if u := g.getLocked(uid); u != nil {
			g.dropTokenLocked(u)
		}
		g.mu.Unlock()
		return nil, ErrNotConnected
	}
	if resp.StatusCode != http.StatusOK {
		return nil, fmt.Errorf("google health %s : %d %s", dataType, resp.StatusCode, strings.TrimSpace(string(raw)))
	}
	return sumRollup(raw, dataType)
}

// sumRollup additionne les valeurs de la réponse dailyRollUp. nil si aucune valeur.
func sumRollup(raw []byte, dataType string) (*float64, error) {
	var body struct {
		RollupDataPoints []map[string]any `json:"rollupDataPoints"`
	}
	if err := json.Unmarshal(raw, &body); err != nil {
		return nil, fmt.Errorf("réponse google health illisible : %w", err)
	}
	// Clé de l'union : "total-calories" -> "totalCalories".
	key := camel(dataType)
	var total float64
	found := false
	for _, p := range body.RollupDataPoints {
		if v, ok := firstNumber(p[key]); ok {
			total += v
			found = true
		}
	}
	if !found {
		return nil, nil
	}
	total = float64(int64(total*10+0.5)) / 10
	return &total, nil
}

// firstNumber cherche la valeur numérique dans l'objet de rollup. La doc ne
// précise pas le nom exact du champ (kcalSum, kcal_sum…), on privilégie donc
// une clé contenant « kcal », sinon le premier nombre trouvé.
func firstNumber(v any) (float64, bool) {
	switch x := v.(type) {
	case float64:
		return x, true
	case map[string]any:
		keys := make([]string, 0, len(x))
		for k := range x {
			keys = append(keys, k)
		}
		sort.Slice(keys, func(i, j int) bool {
			ki := strings.Contains(strings.ToLower(keys[i]), "kcal")
			kj := strings.Contains(strings.ToLower(keys[j]), "kcal")
			if ki != kj {
				return ki
			}
			return keys[i] < keys[j]
		})
		for _, k := range keys {
			if n, ok := firstNumber(x[k]); ok {
				return n, true
			}
		}
	case string:
		f, err := strconv.ParseFloat(strings.TrimSpace(x), 64)
		return f, err == nil
	}
	return 0, false
}

func camel(s string) string {
	parts := strings.Split(s, "-")
	for i := 1; i < len(parts); i++ {
		if parts[i] != "" {
			parts[i] = strings.ToUpper(parts[i][:1]) + parts[i][1:]
		}
	}
	return strings.Join(parts, "")
}
