# The GIF of the README: docs/assets/demo.gif, under 3 MB.
# Regenerate it from the folder of the repo with a release build on PATH:
#   cargo build --release && PATH="$PWD/target/release:$PATH" vhs docs/demo.tape

Output docs/assets/demo.gif

Set Shell "bash"
Set FontSize 16
Set Width 1200
Set Height 720
Set Padding 20
Set TypingSpeed 40ms
Set Theme "Builtin Dark"

Hide
Type "cd $(mktemp -d) && clear"
Enter
Show

Type "fita init demo --demo"
Sleep 300ms
Enter
Sleep 1.5s

Type "fita run customers --project demo"
Sleep 300ms
Enter
Sleep 3s

Type "fita review customers --project demo"
Sleep 300ms
Enter
Sleep 3s
# Same company: accept.
Type "a"
Sleep 2.5s
# Different companies: reject.
Type "r"
Sleep 2.5s
Type "q"
Sleep 2s

Type "clear && fita explain customers cus_00001 --project demo"
Sleep 300ms
Enter
Sleep 5s
