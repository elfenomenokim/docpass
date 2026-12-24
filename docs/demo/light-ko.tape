# Record again from the repository root: vhs docs/demo/light-ko.tape
# Needs docpass and python3 on PATH; writes only to /tmp/docpass-demo.
Output docs/demo/light-ko.gif
Set Shell bash
Set Theme "Catppuccin Latte"
Set FontSize 20
Set Width 1000
Set Height 390
Set Padding 24
Set WindowBar Colorful
Set TypingSpeed 40ms
Hide
Type "export PS1='$ ' DOCPASS_LANG=ko && rm -rf /tmp/docpass-demo && python3 docs/demo/make_files.py /tmp/docpass-demo/plain && cd /tmp/docpass-demo"
Enter
Type "echo spring-1234 > pw.txt && docpass set plain/estimate.xlsx --password-file pw.txt --out . && mv plain/contract.pdf . && rm -r plain"
Enter
Sleep 1s
Type "clear"
Enter
Sleep 800ms
Show
Sleep 500ms
Type "docpass check contract.pdf estimate.xlsx"
Sleep 300ms
Enter
Sleep 2s
Type "docpass open estimate.xlsx --password-file pw.txt"
Sleep 300ms
Enter
Sleep 2s
Type "docpass set contract.pdf --password-file pw.txt"
Sleep 300ms
Enter
Sleep 2s
Type "ls"
Sleep 300ms
Enter
Sleep 2500ms
