// Package googlehealth gère la connexion Google (OpenID Connect + OAuth) et la
// lecture des calories dépensées sur l'API Google Health (successeur de Google
// Fit et de l'API Web Fitbit). Doc : https://developers.google.com/health
//
// OAuth « Web Server » : le secret client reste côté serveur, le navigateur ne
// voit jamais les jetons. Un client OAuth pour l'appli, un jeton par compte,
// stocké dans <dir>/<identifiant Google>.json.
package googlehealth

import (
	"encoding/json"
	"errors"
	"fmt"
	"log"
	"net/http"
	"net/url"
	"os"
	"path/filepath"
	"sync"
	"time"
)

const (
	authURL   = "https://accounts.google.com/o/oauth2/v2/auth"
	tokenURL  = "https://oauth2.googleapis.com/token"
	revokeURL = "https://oauth2.googleapis.com/revoke"
	healthURL = "https://health.googleapis.com/v4"
	scope     = "https://www.googleapis.com/auth/googlehealth.activity_and_fitness.readonly"
	// loginScopes : identité (openid email profile) et lecture Google Health en une connexion.
	loginScopes = "openid email profile " + scope
)

// ErrNotConnected : pas de compte, ou jeton expiré ou révoqué (il faut se reconnecter).
var ErrNotConnected = errors.New("compte Google Health non connecté")

type Token struct {
	AccessToken  string    `json:"access_token"`
	RefreshToken string    `json:"refresh_token"`
	Expiry       time.Time `json:"expiry"`
}

// User : un compte de l'appli. Token nil = Google Health à reconnecter.
type User struct {
	ID    string `json:"id"`
	Email string `json:"email"`
	Name  string `json:"name"`
	Token *Token `json:"token"`
}

type Client struct {
	clientID     string
	clientSecret string
	redirectURL  string
	dir          string
	http         *http.Client

	mu    sync.Mutex
	users map[string]*User
}

// New crée le client. dir est le dossier des comptes (un fichier JSON par compte).
func New(clientID, secret, redirect, dir string) *Client {
	return &Client{
		clientID:     clientID,
		clientSecret: secret,
		redirectURL:  redirect,
		dir:          dir,
		http:         &http.Client{Timeout: 15 * time.Second},
		users:        map[string]*User{},
	}
}

func (g *Client) Configured() bool { return g.clientID != "" && g.clientSecret != "" }

func (g *Client) RedirectURL() string { return g.redirectURL }

// AuthURL : la page de connexion Google, avec l'état anti-CSRF state.
func (g *Client) AuthURL(state string) string {
	q := url.Values{
		"client_id":     {g.clientID},
		"redirect_uri":  {g.redirectURL},
		"response_type": {"code"},
		"scope":         {loginScopes},
		"access_type":   {"offline"},
		// select_account : chacun choisit son compte ; consent : pour obtenir un refresh token.
		"prompt": {"select_account consent"},
		"state":  {state},
	}
	return authURL + "?" + q.Encode()
}

// getLocked charge le compte depuis le disque au premier accès.
func (g *Client) getLocked(uid string) *User {
	if u, ok := g.users[uid]; ok {
		return u
	}
	if !ValidUID(uid) {
		return nil
	}
	b, err := os.ReadFile(filepath.Join(g.dir, uid+".json"))
	if err != nil {
		return nil
	}
	var u User
	if json.Unmarshal(b, &u) != nil || u.ID != uid {
		return nil
	}
	g.users[uid] = &u
	return &u
}

func (g *Client) saveLocked(u *User) error {
	if err := os.MkdirAll(g.dir, 0o700); err != nil {
		return err
	}
	b, _ := json.Marshal(u)
	return os.WriteFile(filepath.Join(g.dir, u.ID+".json"), b, 0o600)
}

// User renvoie une copie du compte (sans les jetons), ou nil s'il n'existe pas.
func (g *Client) User(uid string) *User {
	g.mu.Lock()
	defer g.mu.Unlock()
	u := g.getLocked(uid)
	if u == nil {
		return nil
	}
	return &User{ID: u.ID, Email: u.Email, Name: u.Name}
}

func (g *Client) Connected(uid string) bool {
	g.mu.Lock()
	defer g.mu.Unlock()
	u := g.getLocked(uid)
	return u != nil && u.Token != nil
}

// dropTokenLocked oublie le jeton (expiré ou révoqué) mais garde le compte.
func (g *Client) dropTokenLocked(u *User) {
	u.Token = nil
	if err := g.saveLocked(u); err != nil {
		log.Printf("sauvegarde du compte %s : %v", u.Email, err)
	}
}

// tokenRequest appelle le endpoint token de Google (échange de code ou refresh).
// Renvoie aussi le jeton d'identité, présent lors de l'échange du code.
func (g *Client) tokenRequest(form url.Values) (*Token, string, error) {
	form.Set("client_id", g.clientID)
	form.Set("client_secret", g.clientSecret)
	resp, err := g.http.PostForm(tokenURL, form)
	if err != nil {
		return nil, "", err
	}
	defer resp.Body.Close()
	var body struct {
		AccessToken      string `json:"access_token"`
		RefreshToken     string `json:"refresh_token"`
		IDToken          string `json:"id_token"`
		ExpiresIn        int    `json:"expires_in"`
		Error            string `json:"error"`
		ErrorDescription string `json:"error_description"`
	}
	if err := json.NewDecoder(resp.Body).Decode(&body); err != nil {
		return nil, "", fmt.Errorf("réponse token illisible (%d)", resp.StatusCode)
	}
	if resp.StatusCode != http.StatusOK || body.AccessToken == "" {
		return nil, "", fmt.Errorf("google oauth : %s %s", body.Error, body.ErrorDescription)
	}
	return &Token{
		AccessToken:  body.AccessToken,
		RefreshToken: body.RefreshToken,
		Expiry:       time.Now().Add(time.Duration(body.ExpiresIn) * time.Second),
	}, body.IDToken, nil
}

// Exchange échange le code OAuth : renvoie l'identité et le jeton, sans rien enregistrer.
func (g *Client) Exchange(code string) (Claims, *Token, error) {
	t, idTok, err := g.tokenRequest(url.Values{
		"code":         {code},
		"grant_type":   {"authorization_code"},
		"redirect_uri": {g.redirectURL},
	})
	if err != nil {
		return Claims{}, nil, err
	}
	c, err := ParseIDToken(idTok)
	if err != nil {
		g.Revoke(t)
		return Claims{}, nil, err
	}
	return c, t, nil
}

// Store enregistre (ou met à jour) le compte et son jeton.
func (g *Client) Store(c Claims, t *Token) error {
	g.mu.Lock()
	defer g.mu.Unlock()
	name := c.GivenName
	if name == "" {
		name = c.Name
	}
	if name == "" {
		name = c.Email
	}
	u := g.getLocked(c.Sub)
	if u == nil {
		u = &User{ID: c.Sub}
		g.users[c.Sub] = u
	}
	if t.RefreshToken == "" && u.Token != nil {
		t.RefreshToken = u.Token.RefreshToken
	}
	u.Email, u.Name, u.Token = c.Email, name, t
	return g.saveLocked(u)
}

// AccessToken renvoie un jeton valide pour ce compte, en le rafraîchissant si besoin.
func (g *Client) AccessToken(uid string) (string, error) {
	g.mu.Lock()
	defer g.mu.Unlock()
	u := g.getLocked(uid)
	if u == nil || u.Token == nil {
		return "", ErrNotConnected
	}
	if u.Token.AccessToken != "" && time.Until(u.Token.Expiry) > time.Minute {
		return u.Token.AccessToken, nil
	}
	if u.Token.RefreshToken == "" {
		g.dropTokenLocked(u)
		return "", ErrNotConnected
	}
	t, _, err := g.tokenRequest(url.Values{
		"grant_type":    {"refresh_token"},
		"refresh_token": {u.Token.RefreshToken},
	})
	if err != nil {
		// Refresh token expiré/révoqué (en mode test Google, il expire au bout de 7 jours).
		log.Printf("refresh google échoué (%s) : %v", u.Email, err)
		g.dropTokenLocked(u)
		return "", ErrNotConnected
	}
	if t.RefreshToken == "" {
		t.RefreshToken = u.Token.RefreshToken
	}
	u.Token = t
	if err := g.saveLocked(u); err != nil {
		log.Printf("sauvegarde du jeton (%s) : %v", u.Email, err)
	}
	return t.AccessToken, nil
}

// Revoke révoque un jeton auprès de Google (sans effet si t est nil).
func (g *Client) Revoke(t *Token) {
	if t == nil {
		return
	}
	v := t.RefreshToken
	if v == "" {
		v = t.AccessToken
	}
	if resp, err := g.http.PostForm(revokeURL, url.Values{"token": {v}}); err == nil {
		resp.Body.Close()
	}
}

// Disconnect révoque l'accès Google de ce compte (le compte reste connu).
func (g *Client) Disconnect(uid string) {
	g.mu.Lock()
	defer g.mu.Unlock()
	u := g.getLocked(uid)
	if u == nil {
		return
	}
	g.Revoke(u.Token)
	g.dropTokenLocked(u)
}
