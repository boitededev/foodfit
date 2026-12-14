package web

import (
	"encoding/json"
	"net/http/httptest"
	"strings"
	"testing"
)

func TestSyncMergeLastWriteWins(t *testing.T) {
	st := &syncStore{dir: t.TempDir()}
	a := map[string]record{
		"goal":      {T: 10, V: json.RawMessage(`700`)},
		"entry:abc": {T: 10, V: json.RawMessage(`{"kcal":100}`)},
	}
	if _, err := st.merge("u1", a); err != nil {
		t.Fatal(err)
	}
	// Autre appareil : objectif plus récent, suppression plus ancienne (ignorée), nouvel aliment.
	got, err := st.merge("u1", map[string]record{
		"goal":      {T: 20, V: json.RawMessage(`500`)},
		"entry:abc": {T: 5, V: json.RawMessage(`null`)},
		"entry:def": {T: 15, V: json.RawMessage(`{"kcal":50}`)},
	})
	if err != nil {
		t.Fatal(err)
	}
	if string(got["goal"].V) != "500" || string(got["entry:abc"].V) != `{"kcal":100}` || len(got) != 3 {
		t.Fatalf("fusion inattendue : %+v", got)
	}
	// Suppression plus récente : gardée comme null.
	got, _ = st.merge("u1", map[string]record{"entry:abc": {T: 30, V: json.RawMessage(`null`)}})
	if string(got["entry:abc"].V) != "null" {
		t.Fatalf("suppression perdue : %s", got["entry:abc"].V)
	}
	// Comptes séparés.
	if other, _ := st.merge("u2", nil); len(other) != 0 {
		t.Fatalf("données partagées entre comptes : %+v", other)
	}
}

func TestSyncEndpoint(t *testing.T) {
	s := newTestServer(t)
	h := s.Handler()

	// Sans session : refusé.
	rec := httptest.NewRecorder()
	h.ServeHTTP(rec, httptest.NewRequest("POST", "/api/sync", strings.NewReader(`{"records":{}}`)))
	if rec.Code != 401 {
		t.Fatalf("sans session : code %d", rec.Code)
	}

	// Appel direct avec un compte : valide puis invalide.
	rec = httptest.NewRecorder()
	s.syncData(rec, httptest.NewRequest("POST", "/api/sync", strings.NewReader(`{"records":{"goal":{"t":1,"v":600}}}`)), "123")
	if rec.Code != 200 || !strings.Contains(rec.Body.String(), `"goal":{"t":1,"v":600}`) {
		t.Fatalf("synchro : %d %s", rec.Code, rec.Body)
	}
	for _, body := range []string{`nope`, `{"records":{"goal":{"t":0,"v":1}}}`, `{"records":{"":{"t":1,"v":1}}}`} {
		rec = httptest.NewRecorder()
		s.syncData(rec, httptest.NewRequest("POST", "/api/sync", strings.NewReader(body)), "123")
		if rec.Code != 400 {
			t.Errorf("%s : code %d, attendu 400", body, rec.Code)
		}
	}
	rec = httptest.NewRecorder()
	s.syncData(rec, httptest.NewRequest("POST", "/api/sync", strings.NewReader(`{"records":{}}`)), "../x")
	if rec.Code != 400 {
		t.Errorf("uid dangereux accepté : %d", rec.Code)
	}
}
