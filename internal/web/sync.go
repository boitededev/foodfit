package web

import (
	"encoding/json"
	"errors"
	"io/fs"
	"log"
	"net/http"
	"os"
	"path/filepath"
	"regexp"
	"sync"
)

// Synchronisation des données d'un compte entre ses appareils.
//
// Les données sont une liste de clés (« entry:<id> », « goal », « profile »…),
// chacune avec sa valeur et la date de sa dernière modification (t, en ms).
// Fusion : pour chaque clé, la modification la plus récente gagne.
// Une suppression est une valeur null, gardée pour qu'elle se propage.

type record struct {
	T int64           `json:"t"`
	V json.RawMessage `json:"v"`
}

type syncStore struct {
	dir string
	mu  sync.Mutex
}

var syncUID = regexp.MustCompile(`^[A-Za-z0-9_-]{1,64}$`)

const (
	maxSyncBody = 5 << 20
	maxKeyLen   = 128
)

func (st *syncStore) path(uid string) string { return filepath.Join(st.dir, uid+".json") }

func (st *syncStore) load(uid string) (map[string]record, error) {
	recs := map[string]record{}
	b, err := os.ReadFile(st.path(uid))
	if errors.Is(err, fs.ErrNotExist) {
		return recs, nil
	}
	if err != nil {
		return nil, err
	}
	return recs, json.Unmarshal(b, &recs)
}

func (st *syncStore) save(uid string, recs map[string]record) error {
	if err := os.MkdirAll(st.dir, 0o700); err != nil {
		return err
	}
	b, err := json.Marshal(recs)
	if err != nil {
		return err
	}
	tmp := st.path(uid) + ".tmp"
	if err := os.WriteFile(tmp, b, 0o600); err != nil {
		return err
	}
	return os.Rename(tmp, st.path(uid))
}

// merge applique les modifications reçues et renvoie l'état complet fusionné.
func (st *syncStore) merge(uid string, in map[string]record) (map[string]record, error) {
	st.mu.Lock()
	defer st.mu.Unlock()
	recs, err := st.load(uid)
	if err != nil {
		return nil, err
	}
	changed := false
	for k, r := range in {
		if cur, ok := recs[k]; !ok || r.T > cur.T {
			recs[k] = r
			changed = true
		}
	}
	if changed {
		if err := st.save(uid, recs); err != nil {
			return nil, err
		}
	}
	return recs, nil
}

// POST /api/sync {"records": {...}} → {"records": {...état fusionné...}}
func (s *Server) syncData(w http.ResponseWriter, r *http.Request, uid string) {
	if uid == "" {
		uid = "local" // Google non configuré : un seul utilisateur
	}
	if !syncUID.MatchString(uid) {
		writeError(w, http.StatusBadRequest, "compte invalide")
		return
	}
	var body struct {
		Records map[string]record `json:"records"`
	}
	if err := json.NewDecoder(http.MaxBytesReader(w, r.Body, maxSyncBody)).Decode(&body); err != nil {
		writeError(w, http.StatusBadRequest, "données de synchro invalides")
		return
	}
	for k, rec := range body.Records {
		if k == "" || len(k) > maxKeyLen || rec.T <= 0 || len(rec.V) == 0 {
			writeError(w, http.StatusBadRequest, "données de synchro invalides")
			return
		}
	}
	recs, err := s.sync.merge(uid, body.Records)
	if err != nil {
		log.Printf("synchro %s : %v", uid, err)
		writeError(w, http.StatusInternalServerError, "synchro impossible")
		return
	}
	writeJSON(w, http.StatusOK, map[string]any{"records": recs})
}
