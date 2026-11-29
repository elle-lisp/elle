(elle/epoch 19)
# audited: 2026-11-29
# The case runner: the copy of a test file that prints each assertion as a case, the child that runs it, and the answer.
# tools/cases/overview.md

(fn []
  # assert is a macro, so no function of the copy stands in for it. The copy
  # names this macro where the file names assert.
  (def case-line
    (string "(defmacro case-line (test what)\n"
            "  `(let [[ok? v] (protect ,test)]\n"
            "     (println (if (and ok? v) \"PASS \" \"FAIL \") ,what)))"))

  (def stand-ins
    (string "(def leek-itself leek)\n" "(defn leek [& args]\n"
            "  (def [ok? r] (protect (leek-itself ;args)))\n"
            "  (if ok? r {:result [:raised r] :verdicts [] :err r}))\n"
            "(defn refusal-of [thunk]\n"
            "  (or (get (thunk) :err) {:error :none}))"))

  (def usage "usage: elle tools/cases/main.lisp FILE [LIMIT]\n")

  (defn each-literal [text open close f]
    "TEXT, with each run of OPEN, the content of a string literal and CLOSE
     replaced by what F answers for that content."
    (def out @[])
    (def @from 0)
    (def @at (string/find text open 0))
    (while (not (nil? at))
      (let [start (+ at (length open))
            end (string/find text close start)]
        (push out (slice text from at))
        (push out (f (slice text start end)))
        (assign from (+ end (length close)))
        (assign at (string/find text open from))))
    (push out (slice text from (length text)))
    (string/join out ""))

  (defn split-epoch [text]
    "The epoch line of TEXT, or nil where it opens with none, and the text past it."
    (def lines (string/split text "\n"))
    (if (string/starts-with? (first lines) "(elle/epoch")
      [(first lines) (string/join (rest lines) "\n")]
      [nil text]))

  (defn from-dir [dir path]
    "PATH as an absolute path, read from the directory DIR where it is relative."
    (if (path/absolute? path) path (path/normalize (path/join dir path))))

  (defn copy [path]
    "The text of the file at PATH past its epoch line, as the copy holds it."
    (def dir (path/parent (path/absolute path)))
    (def [_ body] (split-epoch (file/read path)))
    (def cased (string/replace body "(assert " "(case-line "))
    (def imported
      (each-literal cased "(import \"" "\""
                    (fn [spec]
                      (string "(import \""
                              (if (or (string/starts-with? spec "./")
                                      (string/starts-with? spec "../"))
                                (from-dir dir spec)
                                spec) "\""))))
    (each-literal imported "(include-file \"" "\")"
                  (fn [p]
                    (def file (from-dir dir p))
                    (string (copy file)
                            (if (string/ends-with? file "leek/helpers.lisp")
                              (string "\n" stand-ins)
                              "")))))

  (defn program [path]
    "The copy of the test file at PATH: the program its child runs."
    (def [epoch _] (split-epoch (file/read path)))
    (string/join (filter (fn [part] (not (nil? part)))
                         [epoch case-line (copy path)]) "\n"))

  (defn run-child [text limit]
    "Run TEXT as a program in a child elle for at most LIMIT seconds: what it
     wrote as :stdout and :stderr, and its :exit, or nil where the limit ended it."
    (def child (subprocess/exec (elle/executable) ["-"]))
    (def out (ev/spawn (fn [] (string (port/read-all (get child :stdout))))))
    (def err (ev/spawn (fn [] (string (port/read-all (get child :stderr))))))
    (port/write (get child :stdin) text)
    (port/close (get child :stdin))
    (def code (ev/timeout limit (fn [] (subprocess/wait child))))
    (when (nil? code)
      (subprocess/kill child :sigkill)
      (subprocess/wait child))
    {:exit code :stdout (ev/join out) :stderr (ev/join err)})

  (defn judge [path limit]
    "Run the test file at PATH case by case for at most LIMIT seconds: its
     :stdout, its :stderr, and the :exit of the run."
    (def r (run-child (program path) limit))
    (def failed?
      (any? (fn [line] (string/starts-with? line "FAIL "))
            (string/split (get r :stdout) "\n")))
    {:stdout (get r :stdout)
     :stderr (if (nil? (get r :exit))
               (string (get r :stderr) "cases: " path " ran past its limit of "
                       limit " s\n")
               (get r :stderr))
     :exit (if (and (= 0 (get r :exit)) (not failed?)) 0 1)})

  (defn run [args]
    "Run the test file ARGS names case by case, for at most the seconds ARGS
     names after it, or 60: its :stdout, :stderr and :exit."
    (def given (->array args))
    (cond
      (empty? given) {:stdout "" :stderr usage :exit 2}
      (= 1 (length given)) (judge (get given 0) 60)
      true
        (judge (get given 0) (parse-float (get given 1)))))

  {:program program :run run})
