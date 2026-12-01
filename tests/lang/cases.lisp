(elle/epoch 20)
# audited: 2026-11-30
# The case runner prints a line for each assertion of a test file, runs on past a failure, and stops a run at its limit.
# tools/cases/overview.md
#
# The trap: assert is a macro, so a function of that name in the copy does not
# stand in for it inside an included file. The copy rewrites the text.
#
# The trap: the limit races the child's start, and a debug build starts ten
# times later than a release build. So the limit is read off a run that ends.
#
# The counter-factuals: a runner that ran the file as it stands would print
# nothing for `mixed` past its first failure, and nothing for `helped`'s
# assertion inside a helper. A copy that kept each path as written would load
# no module for `helped`, and one that read every path from the test's own
# directory would hand `answer` 3. A runner with no stand-in would end `leeky`
# at its first run, with no case. A runner with no limit would never answer
# for `spins`, and one that dropped a killed child's output would print no
# case for it. A runner that wrote its copy beside the file would leave a
# third file in `spins`'s directory.

(def cases ((import "../../tools/cases/cases")))

(defn plant [root files]
  "Write FILES, an array of [path text] pairs, under ROOT."
  (each [rel text] in files
    (let [path (path/join root rel)]
      (file/mkdir-all (path/parent path))
      (file/write path text))))

(defn text [& lines]
  "LINES as the text of a file, under the epoch line."
  (string (string/join (concat ["(elle/epoch 19)"] (->array lines)) "\n") "\n"))

(defn run [root file &opt limit]
  "The answer of the runner on FILE under ROOT, with LIMIT seconds or 60."
  (cases:run [(path/join root file) (string (or limit 60))]))

(def @start 1)
(with-temp-dir root
  (plant root [["passes.lisp" (text "(assert true \"a\")" "(assert 5 \"b\")")]])
  (let [before (clock/monotonic)
        r (run root "passes.lisp")]
    (assign start (- (clock/monotonic) before))
    (assert (= "PASS a\nPASS b\n" (get r :stdout)) "a line for each case")
    (assert (= 0 (get r :exit)) "a file whose cases all pass exits 0")))

(with-temp-dir root
  (plant root
         [["mixed.lisp"
           (text "(assert (= 1 1) \"one is one\")"
                 "(assert (= 1 2) \"one is two\")"
                 "(assert (error {:error :boom}) \"a condition that raises\")"
                 "(assert true \"the case after\")" "(println \"done\")")]])
  (let [r (run root "mixed.lisp")]
    (assert (= (string "PASS one is one\nFAIL one is two\n"
                       "FAIL a condition that raises\nPASS the case after\ndone\n")
               (get r :stdout)) "a failed case does not end the run")
    (assert (= 1 (get r :exit)) "a file with a failed case exits 1")))

# Two files named mod stand in two directories, and each import reads the one
# beside the file that holds the import.
(with-temp-dir root
  (plant root
         [["helped.lisp"
           (text "(include-file \"sub/helper.lisp\")"
                 "(def here ((import \"./mod\")))"
                 "(assert (= 7 (answer)) \"an import inside an included helper\")"
                 "(assert (= 3 (get here :n)) \"the file's own import\")"
                 "(check false \"an assertion inside a helper\")"
                 "(assert true \"the case after\")")]
          ["sub/helper.lisp"
           (text "(def there ((import \"./mod\")))"
                 "(defn answer [] (get there :n))"
                 "(defn check [x what] (assert x what))")]
          ["sub/mod.lisp" (text "(fn [] {:n 7})")]
          ["mod.lisp" (text "(fn [] {:n 3})")]])
  (let [r (run root "helped.lisp")]
    (assert (= (string "PASS an import inside an included helper\n"
                       "PASS the file's own import\n"
                       "FAIL an assertion inside a helper\nPASS the case after\n")
               (get r :stdout))
            "each path reads from the directory of the file that holds it")))

# `stops` has a kind with no rule, so leek raises an error on it.
(with-temp-dir root
  (plant root
         [["leeky.lisp"
           (text (string "(include-file \""
                         (path/absolute "tests/lang/leek/helpers.lisp") "\")")
                 "(def stops (function [(make-block 0 [{:kind :get :dst 0 :obj 0 :key 0}] (ret 0))]))"
                 "(def ends (function [(make-block 0 [(const-of 0 1)] (ret 0))]))"
                 "(expect-run (leek [stops]) 1 [] \"a run that stops\")"
                 "(expect-stop (refusal-of (fn [] (leek [stops]))) :no-rule :get [nil 0] nil \"the stop\")"
                 "(expect-stop (refusal-of (fn [] (leek [ends]))) :no-rule :get [nil 0] nil \"no stop\")"
                 "(expect-run (leek [ends]) 1 [] \"the run after\")")]])
  (let [r (run root "leeky.lisp")]
    (assert (= (string "FAIL a run that stops: the result\n"
                       "PASS a run that stops: the verdicts\nPASS the stop\n"
                       "FAIL no stop\nPASS the run after: the result\n"
                       "PASS the run after: the verdicts\n") (get r :stdout))
            "a leek error stands in for the answer of its run")))

(with-temp-dir root
  (plant root
         [["raises.lisp"
           (text "(assert true \"before\")"
                 "(error {:error :boom :message \"the form raised\"})"
                 "(assert true \"never\")")]])
  (let [r (run root "raises.lisp")]
    (assert (= "PASS before\n" (get r :stdout))
            "a form that raises outside an assertion ends the run")
    (assert (string/contains? (get r :stderr) "the form raised")
            "and the runner prints the child's error")
    (assert (= 1 (get r :exit)) "and exits 1")))

(with-temp-dir root
  (plant root
         [["spins.lisp"
           (text "(assert true \"first\")" "(while true nil)"
                 "(assert true \"never\")")]
          ["other.lisp" (text "(assert true \"x\")")]])
  (let [r (run root "spins.lisp" (+ 1 (* 4 start)))]
    (assert (= "PASS first\n" (get r :stdout))
            "a run past its limit prints the cases it finished")
    (assert (string/contains? (get r :stderr) "limit")
            "and names the limit on its standard error")
    (assert (= 1 (get r :exit)) "and exits 1")
    (assert (= ["other.lisp" "spins.lisp"] (sort (->array (file/ls root))))
            "and leaves no file beside the test")))

(let [r (cases:run ["tests/lang/leek-twice.lisp"])]
  (assert (= 0 (get r :exit)) "a leek test file whose cases all pass exits 0")
  (assert (not (string/contains? (get r :stdout) "FAIL"))
          "and no case of it fails")
  (assert (string/contains? (get r :stdout)
                            "PASS a container's free alone: the verdicts")
          "and each case of it has a line"))

(let [r (cases:run [])]
  (assert (= 2 (get r :exit)) "a run that names no file exits 2")
  (assert (string/contains? (get r :stderr) "usage")
          "and prints the usage on its standard error"))

(println "cases: ok")
