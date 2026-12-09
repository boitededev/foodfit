package web

import (
	"encoding/base64"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"github.com/boitededev/foodfit/internal/googlehealth"
)

func newTestServer(t *testing.T) *Server {
	t.Helper()
	s, err := New(Config{
		GoogleClientID: "id", GoogleClientSecret: "secret",
		GoogleRedirectURL: "https://localhost/cb", DataDir: t.TempDir(), SessionSecret: "s",
	})
	if err != nil {
		t.Fatal(err)
	}
	return s
}

func TestSessionRoundTripAndTamper(t *testing.T) {
	s := newSessions("secret-de-test", t.TempDir())
	rec := httptest.NewRecorder()
	s.set(rec, true, "1234567890")
	cookie := rec.Result().Cookies()[0]

	req := httptest.NewRequest("GET", "/", nil)
	req.AddCookie(cookie)
	if got := s.user(req); got != "1234567890" {
		t.Fatalf("session lue = %q", got)
	}

	// Cookie modifié pour se faire passer pour un autre compte.
	payload := base64.RawURLEncoding.EncodeToString([]byte("999|" + "9999999999"))
	_, sig, _ := strings.Cut(cookie.Value, ".")
	req = httptest.NewRequest("GET", "/", nil)
	req.AddCookie(&http.Cookie{Name: sessionCookie, Value: payload + "." + sig})
	if got := s.user(req); got != "" {
		t.Fatalf("cookie falsifié accepté : %q", got)
	}

	// Autre secret : la session n'est plus valable.
	other := newSessions("autre-secret", t.TempDir())
	req = httptest.NewRequest("GET", "/", nil)
	req.AddCookie(cookie)
	if got := other.user(req); got != "" {
		t.Fatalf("session acceptée avec un autre secret")
	}
}

func TestAllowList(t *testing.T) {
	l := newAllowList(" a@gmail.com, b@gmail.com ")
	if !l.allows(googlehealth.Claims{Email: "A@gmail.com", EmailVerified: true}) {
		t.Error("a@gmail.com devrait être autorisé (casse ignorée)")
	}
	if l.allows(googlehealth.Claims{Email: "c@gmail.com", EmailVerified: true}) {
		t.Error("c@gmail.com ne devrait pas être autorisé")
	}
	if l.allows(googlehealth.Claims{Email: "b@gmail.com", EmailVerified: false}) {
		t.Error("adresse non vérifiée acceptée")
	}
	if !newAllowList("").allows(googlehealth.Claims{Email: "x@y.z"}) {
		t.Error("liste vide : tout le monde devrait passer")
	}
}

// Deux comptes sur deux téléphones : chacun voit son propre compte.
func TestStatusPerUser(t *testing.T) {
	s := newTestServer(t)
	future := time.Now().Add(time.Hour)
	_ = s.google.Store(googlehealth.Claims{Sub: "1", Email: "a@x.fr", GivenName: "Alex"}, &googlehealth.Token{AccessToken: "tokA", Expiry: future})
	_ = s.google.Store(googlehealth.Claims{Sub: "2", Email: "b@x.fr", GivenName: "Sam"}, &googlehealth.Token{AccessToken: "tokB", Expiry: future})
	h := s.Handler()

	status := func(uid string) map[string]any {
		rec := httptest.NewRecorder()
		s.sessions.set(rec, false, uid)
		req := httptest.NewRequest("GET", "/api/health/status", nil)
		req.AddCookie(rec.Result().Cookies()[0])
		out := httptest.NewRecorder()
		h.ServeHTTP(out, req)
		var m map[string]any
		_ = json.Unmarshal(out.Body.Bytes(), &m)
		return m
	}
	for uid, name := range map[string]string{"1": "Alex", "2": "Sam"} {
		m := status(uid)
		u, _ := m["user"].(map[string]any)
		if u["name"] != name || m["connected"] != true {
			t.Errorf("compte %s = %v", uid, m)
		}
	}
}

func TestProtectedRouteNeedsSession(t *testing.T) {
	rec := httptest.NewRecorder()
	newTestServer(t).Handler().ServeHTTP(rec, httptest.NewRequest("GET", "/api/food/search?q=pain", nil))
	if rec.Code != http.StatusUnauthorized {
		t.Fatalf("sans session : %d", rec.Code)
	}
}

// Les fichiers embarqués sont servis, avec un ETag qui permet le 304.
func TestEmbeddedAssets(t *testing.T) {
	h := newTestServer(t).Handler()
	for path, ctype := range map[string]string{
		"/":                     "text/html",
		"/sw.js":                "javascript",
		"/manifest.webmanifest": "application/manifest+json",
		"/static/css/app.css":   "text/css",
	} {
		rec := httptest.NewRecorder()
		h.ServeHTTP(rec, httptest.NewRequest("GET", path, nil))
		if rec.Code != http.StatusOK || !strings.Contains(rec.Header().Get("Content-Type"), ctype) {
			t.Errorf("%s : %d %q", path, rec.Code, rec.Header().Get("Content-Type"))
		}
		if path == "/" {
			continue
		}
		etag := rec.Header().Get("ETag")
		req := httptest.NewRequest("GET", path, nil)
		req.Header.Set("If-None-Match", etag)
		rec = httptest.NewRecorder()
		h.ServeHTTP(rec, req)
		if etag == "" || rec.Code != http.StatusNotModified {
			t.Errorf("%s : ETag %q, revalidation %d", path, etag, rec.Code)
		}
	}
	rec := httptest.NewRecorder()
	h.ServeHTTP(rec, httptest.NewRequest("GET", "/static/", nil))
	if rec.Code != http.StatusNotFound {
		t.Errorf("listing de /static/ : %d", rec.Code)
	}
}
