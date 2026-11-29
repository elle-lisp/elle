(elle/epoch 19)
# audited: 2026-11-29
# Applies the ledger rows one commit removed, rewrote and added to the file as the rebuilt branch holds it.
# tools/land/overview.md
# docs/ratchet.md
#
# A row is one top-level bracket form whose first token is its subject, as
# lib/ratchet/repin.lisp scans it, and its key is its subject and axis.

(fn []
  (def repin ((import "std/ratchet/repin")))

  (defn rows-of [text]
    "TEXT's rows as {:keys [key ...] :at {key {:start :end :text :subject :axis}}}."
    (let [@ks @[]
          @at @{}]
      (each r in (repin:rows-in text)
        (let [ts (get r :tokens)
              first-token (get (get ts 0) :text)]
          (when (and (>= (length ts) 2) (string/starts-with? first-token "\""))
            (let [subject (first (read-all first-token))
                  axis (get (get ts 1) :text)
                  k (string subject "\t" axis)]
              (push ks k)
              (put at k
                   {:start (get r :start)
                    :end (get r :end)
                    :text (slice text (get r :start) (get r :end))
                    :subject subject
                    :axis (slice axis 1 (length axis))})))))
      {:keys ks :at at}))

  (defn skeleton [text]
    "TEXT with every row taken out, as its lines that are not blank."
    (let [rs (rows-of text)
          @out ""
          @from 0]
      (each k in (get rs :keys)
        (let [r (get (get rs :at) k)]
          (assign out (string out (slice text from (get r :start))))
          (assign from (get r :end))))
      (assign out (string out (slice text from (length text))))
      (filter (fn [line] (not (empty? (string/trim line))))
              (string/split out "\n"))))

  (defn rows-only? [before after]
    "Does the edit from BEFORE to AFTER touch rows alone?"
    (= (skeleton before) (skeleton after)))

  (defn line-end [text i]
    (let [e (string/find text "\n" i)]
      (if e (+ e 1) (length text))))

  (defn line-start [text i]
    (let [@j i]
      (while (and (> j 0) (not (= (get text (- j 1)) "\n"))) (assign j (- j 1)))
      j))

  (defn put-span [text from to with]
    (string (slice text 0 from) with (slice text to (length text))))

  (defn conflict [k]
    (error {:error :land-refusal
            :message (string "main and the commit both changed the row "
                             (string/replace k "\t" " "))}))

  (defn apply-edit [current before after]
    "CURRENT with the rows the edit from BEFORE to AFTER removed, rewrote and
     added, or a refusal naming a row CURRENT changed too."
    (let [b (rows-of before)
          a (rows-of after)
          @text current]
      (defn now [k]
        (get (get (rows-of text) :at) k))
      (each k in (get b :keys)
        (let [was (get (get b :at) k)
              will (get (get a :at) k)
              here (now k)]
          (cond
            (and (nil? will) here)
              (if (= (get here :text) (get was :text))
                (assign
                  text
                  (put-span text (line-start text (get here :start))
                            (line-end text (get here :end)) ""))
                (conflict k))
            (and will (not (= (get will :text) (get was :text))))
              (cond
                (and here (= (get here :text) (get was :text)))
                  (assign
                    text
                    (put-span text (get here :start) (get here :end)
                              (get will :text)))
                (and here (= (get here :text) (get will :text))) nil
                true (conflict k))
            true nil)))
      (each k in (get a :keys)
        (when (nil? (get (get b :at) k))
          (let [will (get (get a :at) k)
                here (now k)]
            (cond
              (nil? here)
                (assign
                  text
                  (repin:adopt text (get will :text) (get will :subject)
                               (get will :axis)))
              (= (get here :text) (get will :text)) nil
              true (conflict k)))))
      text))

  {:rows-only? rows-only? :apply-edit apply-edit})
