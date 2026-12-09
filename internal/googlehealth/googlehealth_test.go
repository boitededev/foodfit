package googlehealth

import (
	"encoding/base64"
	"encoding/json"
	"testing"
	"time"
)

func fakeIDToken(c Claims) string {
	b, _ := json.Marshal(c)
	return "x." + base64.RawURLEncoding.EncodeToString(b) + ".y"
}

func TestValidUID(t *testing.T) {
	for uid, want := range map[string]bool{"1234": true, "": false, "../x": false, "12a": false} {
		if ValidUID(uid) != want {
			t.Errorf("ValidUID(%q) != %v", uid, want)
		}
	}
}

func TestParseIDToken(t *testing.T) {
	c, err := ParseIDToken(fakeIDToken(Claims{Sub: "42", Email: "a@gmail.com", GivenName: "Alex"}))
	if err != nil || c.Sub != "42" || c.GivenName != "Alex" {
		t.Fatalf("ParseIDToken : %+v %v", c, err)
	}
	if _, err := ParseIDToken(fakeIDToken(Claims{Sub: "../../etc"})); err == nil {
		t.Fatal("sub invalide accepté")
	}
	if _, err := ParseIDToken("pas-un-jeton"); err == nil {
		t.Fatal("jeton mal formé accepté")
	}
}

// Deux comptes : chacun garde son propre jeton, y compris après un redémarrage.
func TestTwoUsersAreSeparate(t *testing.T) {
	dir := t.TempDir()
	g := New("id", "secret", "https://localhost/cb", dir)
	future := time.Now().Add(time.Hour)
	_ = g.Store(Claims{Sub: "1", Email: "a@x.fr", GivenName: "Alex"}, &Token{AccessToken: "tokA", Expiry: future})
	_ = g.Store(Claims{Sub: "2", Email: "b@x.fr", Name: "Sam Martin"}, &Token{AccessToken: "tokB", Expiry: future})

	g = New("id", "secret", "https://localhost/cb", dir)
	for uid, want := range map[string]string{"1": "tokA", "2": "tokB"} {
		if got, err := g.AccessToken(uid); err != nil || got != want {
			t.Errorf("jeton de %s = %q, %v", uid, got, err)
		}
	}
	if u := g.User("2"); u == nil || u.Name != "Sam Martin" || u.Token != nil {
		t.Errorf("User(2) = %+v (le jeton ne doit pas sortir)", u)
	}

	g.mu.Lock()
	g.dropTokenLocked(g.getLocked("1"))
	g.mu.Unlock()
	if g.Connected("1") || !g.Connected("2") {
		t.Error("la déconnexion d'un compte a touché l'autre")
	}
	if _, err := g.AccessToken("1"); err != ErrNotConnected {
		t.Errorf("compte 1 déconnecté : %v", err)
	}
}

func TestSumRollup(t *testing.T) {
	raw := []byte(`{"rollupDataPoints":[
		{"totalCalories":{"count":3,"kcalSum":1200.04}},
		{"totalCalories":{"kcalSum":"800"}}
	]}`)
	got, err := sumRollup(raw, TotalCalories)
	if err != nil || got == nil || *got != 2000 {
		t.Fatalf("sumRollup = %v, %v", got, err)
	}
	got, err = sumRollup([]byte(`{"rollupDataPoints":[]}`), TotalCalories)
	if err != nil || got != nil {
		t.Fatalf("jour sans donnée = %v, %v", got, err)
	}
}
