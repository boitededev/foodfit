package web

// Comptes : chaque personne se connecte avec son compte Google.
// La connexion donne à la fois son identité (OpenID Connect) et son jeton
// Google Health. Le serveur garde une session signée dans un cookie HttpOnly.

import (
	"crypto/hmac"
	"crypto/rand"
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"log"
	"net/http"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"time"

	"github.com/boitededev/foodfit/internal/googlehealth"
)

const (
	sessionCookie = "fitfood_session"
	sessionMaxAge = 365 * 24 * time.Hour
)

type sessions struct {
	secret []byte
}

// newSessions lit SESSION_SECRET, sinon un secret aléatoire gardé dans dataDir
// (pour que les sessions survivent à un redémarrage).
func newSessions(envSecret, dataDir string) *sessions {
	if envSecret != "" {
		return &sessions{secret: []byte(envSecret)}
	}
	path := filepath.Join(dataDir, "session_secret")
	if b, err := os.ReadFile(path); err == nil && len(b) >= 32 {
		return &sessions{secret: b}
	}
	b := make([]byte, 32)
	_, _ = rand.Read(b)
	secret := []byte(hex.EncodeToString(b))
	if err := os.MkdirAll(dataDir, 0o700); err == nil {
		if err := os.WriteFile(path, secret, 0o600); err != nil {
			log.Printf("secret de session non enregistré : %v", err)
		}
	}
	return &sessions{secret: secret}
}

func (s *sessions) sign(payload string) string {
	m := hmac.New(sha256.New, s.secret)
	m.Write([]byte(payload))
	return base64.RawURLEncoding.EncodeToString(m.Sum(nil))
}

func (s *sessions) set(w http.ResponseWriter, secure bool, uid string) {
	exp := time.Now().Add(sessionMaxAge).Unix()
	payload := uid + "|" + strconv.FormatInt(exp, 10)
	http.SetCookie(w, &http.Cookie{
		Name:     sessionCookie,
		Value:    base64.RawURLEncoding.EncodeToString([]byte(payload)) + "." + s.sign(payload),
		Path:     "/",
		MaxAge:   int(sessionMaxAge.Seconds()),
		HttpOnly: true,
		Secure:   secure,
		SameSite: http.SameSiteLaxMode,
	})
}

func (s *sessions) clear(w http.ResponseWriter, secure bool) {
	http.SetCookie(w, &http.Cookie{
		Name: sessionCookie, Path: "/", MaxAge: -1,
		HttpOnly: true, Secure: secure, SameSite: http.SameSiteLaxMode,
	})
}

// user renvoie l'identifiant Google de la session, ou "" si pas de session valide.
func (s *sessions) user(r *http.Request) string {
	c, err := r.Cookie(sessionCookie)
	if err != nil {
		return ""
	}
	enc, sig, ok := strings.Cut(c.Value, ".")
	if !ok {
		return ""
	}
	raw, err := base64.RawURLEncoding.DecodeString(enc)
	if err != nil {
		return ""
	}
	payload := string(raw)
	if !hmac.Equal([]byte(sig), []byte(s.sign(payload))) {
		return ""
	}
	uid, expStr, ok := strings.Cut(payload, "|")
	exp, err := strconv.ParseInt(expStr, 10, 64)
	if !ok || err != nil || time.Now().Unix() > exp || !googlehealth.ValidUID(uid) {
		return ""
	}
	return uid
}

// secureRequest : la connexion du navigateur est-elle en HTTPS ? Derrière un tunnel
// ou un reverse proxy, le HTTPS s'arrête avant le serveur (r.TLS vide) : on se fie
// alors à l'URL publique de GOOGLE_REDIRECT_URL.
func (s *Server) secureRequest(r *http.Request) bool {
	return r.TLS != nil || strings.HasPrefix(s.google.RedirectURL(), "https://")
}

// allowList : adresses autorisées (ALLOWED_EMAILS, séparées par des virgules).
// Vide : tout compte accepté par Google (en mode test, seuls les testeurs).
type allowList map[string]bool

func newAllowList(v string) allowList {
	l := allowList{}
	for e := range strings.SplitSeq(v, ",") {
		if e = strings.ToLower(strings.TrimSpace(e)); e != "" {
			l[e] = true
		}
	}
	return l
}

func (l allowList) allows(c googlehealth.Claims) bool {
	if len(l) == 0 {
		return true
	}
	return c.EmailVerified && l[strings.ToLower(c.Email)]
}

// withUser protège une route : il faut une session valide (si Google est configuré).
// Sans Google configuré, l'appli reste utilisable sans compte (uid vide).
func (s *Server) withUser(next func(http.ResponseWriter, *http.Request, string)) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if !s.google.Configured() {
			next(w, r, "")
			return
		}
		uid := s.sessions.user(r)
		if uid == "" || s.google.User(uid) == nil {
			writeError(w, http.StatusUnauthorized, "Connecte-toi avec ton compte Google pour utiliser l'appli")
			return
		}
		next(w, r, uid)
	}
}
