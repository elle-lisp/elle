(elle/epoch 20)
# audited: 2026-12-01
## elle test — --promote: render an ad-hoc form's syntax into <corpus>/<name>.lisp.
## docs/test-corpus.md
## docs/test-cli.md
##
## A fragment of one module (see store.lisp).

(defn do-promote [conn opts]
  (let [id (get (get opts :promote) 0)
        name (get (get opts :promote) 1)
        rows (sqlite:query conn
                           (string "SELECT src AS src FROM form "
                                   "WHERE hash = ?1 AND origin = ':adhoc' LIMIT 1")
                           [id])]
    (if (empty? rows)
      (begin
        (eprintln "promote: no ad-hoc form with id " id)
        (os/exit 1))
      # The runner read the ad-hoc form at this elle's epoch.
      (let [src (get (get rows 0) :src)
            dir (get opts :corpus)
            out (string dir "/" name ".lisp")]
        (file/mkdir-all dir)
        (spit out (string "(elle/epoch " (elle/epoch) ")\n" src "\n"))
        (sqlite:close conn)
        (os/exit 0)))))
