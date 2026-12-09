package web

import (
	"crypto/rand"
	"encoding/hex"
	"errors"
	"log"
	"net/http"
	"strings"
	"time"

	"github.com/boitededev/foodfit/internal/googlehealth"
	"github.com/boitededev/foodfit/internal/off"
)

const stateCookie = "fitfood_oauth_state"

// --- aliments (Open Food Facts) ---

// Message montré à l'utilisateur quand Open Food Facts échoue (le détail technique va dans les logs).
const offUnavailable = "Open Food Facts ne répond pas. Réessaie dans un instant ou saisis le code-barre."

func (s *Server) foodByEAN(w http.ResponseWriter, r *http.Request, _ string) {
	ean := r.PathValue("ean")
	if !off.ValidEAN(ean) {
		writeError(w, http.StatusBadRequest, "code-barre invalide (8 à 14 chiffres)")
		return
	}
	f, err := s.off.ByEAN(ean)
	if errors.Is(err, off.ErrNotFound) {
		writeError(w, http.StatusNotFound, err.Error())
		return
	}
	if err != nil {
		log.Printf("open food facts (ean %s) : %v", ean, err)
		writeError(w, http.StatusBadGateway, offUnavailable)
		return
	}
	writeJSON(w, http.StatusOK, f)
}

func (s *Server) foodSearch(w http.ResponseWriter, r *http.Request, _ string) {
	q := strings.TrimSpace(r.URL.Query().Get("q"))
	if len([]rune(q)) < 2 {
		writeError(w, http.StatusBadRequest, "Tape au moins 2 lettres")
		return
	}
	if len([]rune(q)) > 100 {
		writeError(w, http.StatusBadRequest, "Recherche trop longue")
		return
	}
	foods, err := s.off.Search(q)
	if err != nil {
		log.Printf("open food facts (recherche %q) : %v", q, err)
		writeError(w, http.StatusBadGateway, offUnavailable)
		return
	}
	writeJSON(w, http.StatusOK, foods)
}

// --- connexion Google ---

func randomState() string {
	b := make([]byte, 16)
	_, _ = rand.Read(b)
	return hex.EncodeToString(b)
}

func (s *Server) googleLogin(w http.ResponseWriter, r *http.Request) {
	if !s.google.Configured() {
		http.Error(w, "GOOGLE_CLIENT_ID / GOOGLE_CLIENT_SECRET non configurés (voir README)", http.StatusServiceUnavailable)
		return
	}
	state := randomState()
	http.SetCookie(w, &http.Cookie{
		Name: stateCookie, Value: state, Path: "/auth/google",
		MaxAge: 600, HttpOnly: true, SameSite: http.SameSiteLaxMode, Secure: s.secureRequest(r),
	})
	http.Redirect(w, r, s.google.AuthURL(state), http.StatusFound)
}

func (s *Server) googleCallback(w http.ResponseWriter, r *http.Request) {
	c, err := r.Cookie(stateCookie)
	if err != nil || c.Value == "" || c.Value != r.URL.Query().Get("state") {
		http.Error(w, "état OAuth invalide, recommence la connexion", http.StatusBadRequest)
		return
	}
	http.SetCookie(w, &http.Cookie{Name: stateCookie, Path: "/auth/google", MaxAge: -1})
	if e := r.URL.Query().Get("error"); e != "" {
		http.Redirect(w, r, "/?google=refuse", http.StatusFound)
		return
	}
	claims, tok, err := s.google.Exchange(r.URL.Query().Get("code"))
	if err != nil {
		log.Printf("échange oauth : %v", err)
		http.Redirect(w, r, "/?google=erreur", http.StatusFound)
		return
	}
	if !s.allowed.allows(claims) {
		log.Printf("connexion refusée : %s n'est pas dans ALLOWED_EMAILS", claims.Email)
		s.google.Revoke(tok)
		http.Redirect(w, r, "/?google=interdit", http.StatusFound)
		return
	}
	if err := s.google.Store(claims, tok); err != nil {
		log.Printf("enregistrement du compte %s : %v", claims.Email, err)
		http.Redirect(w, r, "/?google=erreur", http.StatusFound)
		return
	}
	s.sessions.set(w, s.secureRequest(r), claims.Sub)
	http.Redirect(w, r, "/?google=ok", http.StatusFound)
}

// logout : déconnecte ce téléphone et révoque l'accès Google Health du compte.
func (s *Server) logout(w http.ResponseWriter, r *http.Request) {
	if uid := s.sessions.user(r); uid != "" {
		s.google.Disconnect(uid)
	}
	s.sessions.clear(w, s.secureRequest(r))
	writeJSON(w, http.StatusOK, map[string]bool{"connected": false})
}

// --- dépense (Google Health) ---

func (s *Server) healthStatus(w http.ResponseWriter, r *http.Request) {
	out := map[string]any{"configured": s.google.Configured(), "connected": false, "user": nil}
	if uid := s.sessions.user(r); uid != "" {
		if u := s.google.User(uid); u != nil {
			out["user"] = map[string]string{"id": u.ID, "name": u.Name, "email": u.Email}
			out["connected"] = s.google.Connected(uid)
		}
	}
	writeJSON(w, http.StatusOK, out)
}

func (s *Server) healthCalories(w http.ResponseWriter, r *http.Request, uid string) {
	if uid == "" {
		writeError(w, http.StatusUnauthorized, googlehealth.ErrNotConnected.Error())
		return
	}
	day, err := time.Parse("2006-01-02", r.URL.Query().Get("date"))
	if err != nil {
		writeError(w, http.StatusBadRequest, "date attendue au format AAAA-MM-JJ")
		return
	}
	total, errT := s.google.DailyKcal(uid, googlehealth.TotalCalories, day)
	if errors.Is(errT, googlehealth.ErrNotConnected) {
		writeError(w, http.StatusUnauthorized, errT.Error())
		return
	}
	active, errA := s.google.DailyKcal(uid, googlehealth.ActiveEnergyBurned, day)
	if errT != nil && errA != nil {
		log.Printf("google health : %v / %v", errT, errA)
		writeError(w, http.StatusBadGateway, "Google Health ne répond pas")
		return
	}
	if errT != nil {
		log.Printf("google health %s : %v", googlehealth.TotalCalories, errT)
	}
	if errA != nil {
		log.Printf("google health %s : %v", googlehealth.ActiveEnergyBurned, errA)
	}
	writeJSON(w, http.StatusOK, map[string]any{
		"date":       day.Format("2006-01-02"),
		"totalKcal":  total,
		"activeKcal": active,
	})
}
