// Commande fitfood : lit la configuration (.env puis environnement) et lance le serveur.
package main

import (
	"bufio"
	"context"
	"errors"
	"log"
	"net/http"
	"os"
	"os/signal"
	"path/filepath"
	"strings"
	"syscall"
	"time"

	"github.com/boitededev/foodfit/internal/web"
)

// loadDotEnv charge un fichier .env simple (CLE=valeur) sans écraser l'environnement.
func loadDotEnv(path string) {
	f, err := os.Open(path)
	if err != nil {
		return
	}
	defer f.Close()
	sc := bufio.NewScanner(f)
	for sc.Scan() {
		line := strings.TrimSpace(sc.Text())
		if line == "" || strings.HasPrefix(line, "#") {
			continue
		}
		k, v, ok := strings.Cut(line, "=")
		if !ok {
			continue
		}
		k, v = strings.TrimSpace(k), strings.Trim(strings.TrimSpace(v), `"'`)
		if _, exists := os.LookupEnv(k); !exists {
			os.Setenv(k, v)
		}
	}
	if err := sc.Err(); err != nil {
		log.Printf("lecture de %s : %v", path, err)
	}
}

func env(k, def string) string {
	if v := os.Getenv(k); v != "" {
		return v
	}
	return def
}

func main() {
	loadDotEnv(".env")
	addr := env("ADDR", ":8090")
	dataDir := env("DATA_DIR", "./data")

	srv, err := web.New(web.Config{
		GoogleClientID:     os.Getenv("GOOGLE_CLIENT_ID"),
		GoogleClientSecret: os.Getenv("GOOGLE_CLIENT_SECRET"),
		GoogleRedirectURL:  env("GOOGLE_REDIRECT_URL", "http://localhost:8090/auth/google/callback"),
		DataDir:            dataDir,
		SessionSecret:      os.Getenv("SESSION_SECRET"),
		AllowedEmails:      os.Getenv("ALLOWED_EMAILS"),
	})
	if err != nil {
		log.Fatal(err)
	}

	if _, err := os.Stat(filepath.Join(dataDir, "google_token.json")); err == nil {
		log.Println("data/google_token.json (ancienne version mono-compte) n'est plus utilisé : chacun se reconnecte une fois, puis le fichier peut être supprimé")
	}
	if !srv.GoogleConfigured() {
		log.Println("Google Health non configuré : renseigne GOOGLE_CLIENT_ID et GOOGLE_CLIENT_SECRET dans .env (l'appli marche alors sans comptes)")
	} else if srv.OpenToAllTesters() {
		log.Println("ALLOWED_EMAILS vide : tout compte testeur de l'appli Google peut se connecter")
	}

	hs := &http.Server{
		Addr:              addr,
		Handler:           srv.Handler(),
		ReadHeaderTimeout: 10 * time.Second,
		ReadTimeout:       30 * time.Second,
		// Une requête calories enchaîne deux appels Google (15 s chacun au plus).
		WriteTimeout: 45 * time.Second,
		IdleTimeout:  2 * time.Minute,
	}

	// Arrêt propre sur SIGTERM (systemctl stop/restart) : les requêtes en cours se terminent.
	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer stop()
	go func() {
		<-ctx.Done()
		shutdown, cancel := context.WithTimeout(context.Background(), 10*time.Second)
		defer cancel()
		if err := hs.Shutdown(shutdown); err != nil {
			log.Printf("arrêt : %v", err)
		}
	}()

	// HTTPS si un certificat est fourni (exigé par Google hors localhost, et par les PWA).
	cert, key := os.Getenv("TLS_CERT"), os.Getenv("TLS_KEY")
	if cert != "" && key != "" {
		log.Printf("FitFood démarré sur https://localhost%s", addr)
		err = hs.ListenAndServeTLS(cert, key)
	} else {
		log.Printf("FitFood démarré en HTTP sur %s (HTTPS assuré par le tunnel ou le proxy devant)", addr)
		err = hs.ListenAndServe()
	}
	if !errors.Is(err, http.ErrServerClosed) {
		log.Fatal(err)
	}
	log.Println("FitFood arrêté")
}
