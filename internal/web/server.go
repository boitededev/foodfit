// Package web sert la PWA (page, fichiers statiques embarqués dans le binaire)
// et l'API JSON utilisée par le front.
package web

import (
	"crypto/sha256"
	"embed"
	"encoding/hex"
	"encoding/json"
	"html/template"
	"io/fs"
	"log"
	"net/http"
	"path/filepath"
	"strings"

	"github.com/boitededev/foodfit/internal/googlehealth"
	"github.com/boitededev/foodfit/internal/off"
)

//go:embed templates static
var assets embed.FS

type Config struct {
	GoogleClientID     string
	GoogleClientSecret string
	GoogleRedirectURL  string
	// DataDir contient users/ (un fichier par compte), sync/ (données synchronisées) et session_secret.
	DataDir       string
	SessionSecret string
	// AllowedEmails : adresses séparées par des virgules ; vide = tout testeur de l'appli Google.
	AllowedEmails string
}

type Server struct {
	off      *off.Client
	google   *googlehealth.Client
	sessions *sessions
	sync     *syncStore
	allowed  allowList
	page     *template.Template
	etags    map[string]string
}

func New(cfg Config) (*Server, error) {
	page, err := template.ParseFS(assets, "templates/index.tmpl")
	if err != nil {
		return nil, err
	}
	etags, err := hashFiles(assets, "static")
	if err != nil {
		return nil, err
	}
	return &Server{
		off:      off.New(),
		google:   googlehealth.New(cfg.GoogleClientID, cfg.GoogleClientSecret, cfg.GoogleRedirectURL, filepath.Join(cfg.DataDir, "users")),
		sessions: newSessions(cfg.SessionSecret, cfg.DataDir),
		sync:     &syncStore{dir: filepath.Join(cfg.DataDir, "sync")},
		allowed:  newAllowList(cfg.AllowedEmails),
		page:     page,
		etags:    etags,
	}, nil
}

// GoogleConfigured : les identifiants OAuth sont renseignés (sinon l'appli marche sans comptes).
func (s *Server) GoogleConfigured() bool { return s.google.Configured() }

// OpenToAllTesters : Google configuré mais aucune adresse dans ALLOWED_EMAILS.
func (s *Server) OpenToAllTesters() bool { return len(s.allowed) == 0 }

func (s *Server) Handler() http.Handler {
	mux := http.NewServeMux()

	mux.Handle("GET /static/", s.static("", "public, max-age=0, must-revalidate"))
	// Le service worker doit être servi à la racine pour contrôler toute l'appli.
	mux.Handle("GET /sw.js", s.static("/static/sw.js", "no-cache"))
	mux.Handle("GET /manifest.webmanifest", s.static("/static/manifest.webmanifest", "no-cache"))

	mux.HandleFunc("GET /{$}", s.home)

	mux.HandleFunc("GET /api/food/ean/{ean}", s.withUser(s.foodByEAN))
	mux.HandleFunc("GET /api/food/search", s.withUser(s.foodSearch))

	mux.HandleFunc("POST /api/sync", s.withUser(s.syncData))
	mux.HandleFunc("GET /api/health/status", s.healthStatus)
	mux.HandleFunc("GET /api/health/calories", s.withUser(s.healthCalories))
	mux.HandleFunc("GET /auth/google/login", s.googleLogin)
	mux.HandleFunc("GET /auth/google/callback", s.googleCallback)
	mux.HandleFunc("POST /auth/logout", s.logout)

	return securityHeaders(mux)
}

func (s *Server) home(w http.ResponseWriter, r *http.Request) {
	w.Header().Set("Content-Type", "text/html; charset=utf-8")
	w.Header().Set("Cache-Control", "no-cache")
	if err := s.page.Execute(w, nil); err != nil {
		log.Printf("page d'accueil : %v", err)
	}
}

// static sert un fichier embarqué. path force un fichier précis (sw.js, manifest) ;
// vide, l'URL /static/... est utilisée telle quelle. L'ETag (empreinte du contenu)
// permet au navigateur de revalider sans retélécharger : les fichiers embarqués
// n'ont pas de date de modification.
func (s *Server) static(path, cacheControl string) http.Handler {
	files := http.FileServerFS(assets)
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if path != "" {
			u := *r.URL
			u.Path = path
			r2 := *r
			r2.URL = &u
			r = &r2
		}
		if strings.HasSuffix(r.URL.Path, "/") {
			http.NotFound(w, r)
			return
		}
		if etag, ok := s.etags[strings.TrimPrefix(r.URL.Path, "/")]; ok {
			w.Header().Set("ETag", etag)
		}
		if strings.HasSuffix(r.URL.Path, ".webmanifest") {
			w.Header().Set("Content-Type", "application/manifest+json")
		}
		w.Header().Set("Cache-Control", cacheControl)
		files.ServeHTTP(w, r)
	})
}

func hashFiles(fsys fs.FS, root string) (map[string]string, error) {
	etags := map[string]string{}
	err := fs.WalkDir(fsys, root, func(p string, d fs.DirEntry, err error) error {
		if err != nil || d.IsDir() {
			return err
		}
		b, err := fs.ReadFile(fsys, p)
		if err != nil {
			return err
		}
		sum := sha256.Sum256(b)
		etags[p] = `"` + hex.EncodeToString(sum[:8]) + `"`
		return nil
	})
	return etags, err
}

func securityHeaders(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		h := w.Header()
		h.Set("X-Content-Type-Options", "nosniff")
		h.Set("Referrer-Policy", "same-origin")
		h.Set("X-Frame-Options", "DENY")
		next.ServeHTTP(w, r)
	})
}

func writeJSON(w http.ResponseWriter, status int, v any) {
	w.Header().Set("Content-Type", "application/json; charset=utf-8")
	w.WriteHeader(status)
	_ = json.NewEncoder(w).Encode(v)
}

func writeError(w http.ResponseWriter, status int, msg string) {
	writeJSON(w, status, map[string]string{"error": msg})
}
