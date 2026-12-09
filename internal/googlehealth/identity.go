package googlehealth

import (
	"encoding/base64"
	"encoding/json"
	"errors"
	"strings"
)

// Claims : les informations d'identité du jeton OpenID Connect.
type Claims struct {
	Sub           string `json:"sub"`
	Email         string `json:"email"`
	EmailVerified bool   `json:"email_verified"`
	Name          string `json:"name"`
	GivenName     string `json:"given_name"`
}

// ParseIDToken lit les informations du jeton d'identité. La signature n'est pas
// vérifiée : le jeton vient directement du endpoint token de Google, en HTTPS,
// ce que la norme OpenID Connect (§3.1.3.7) accepte à la place de la signature.
func ParseIDToken(tok string) (Claims, error) {
	var c Claims
	parts := strings.Split(tok, ".")
	if len(parts) != 3 {
		return c, errors.New("jeton d'identité absent ou mal formé")
	}
	raw, err := base64.RawURLEncoding.DecodeString(parts[1])
	if err != nil {
		return c, err
	}
	if err := json.Unmarshal(raw, &c); err != nil {
		return c, err
	}
	if !ValidUID(c.Sub) {
		return c, errors.New("identifiant Google inattendu")
	}
	return c, nil
}

// ValidUID : l'identifiant Google (« sub ») est une suite de chiffres. On le
// vérifie car il sert de nom de fichier.
func ValidUID(uid string) bool {
	if uid == "" || len(uid) > 64 {
		return false
	}
	for _, c := range uid {
		if c < '0' || c > '9' {
			return false
		}
	}
	return true
}
