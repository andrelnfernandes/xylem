"""Makes a folder of downloads that deserve a look, for the video's scenes of
the reports: suspect.py FOLDER. Everything in it is harmless and fictional:
a Word document that says it has macros and a remote template (the macro part
is one byte, the address is in .example), a C program that only returns,
built without its protections, and names and modes the Scan view points at."""
import os, subprocess, sys, zipfile

out = sys.argv[1]
os.makedirs(out)


def docm(name, parts):
    with zipfile.ZipFile(os.path.join(out, name), "w", zipfile.ZIP_DEFLATED) as z:
        for part, text in parts:
            z.writestr(zipfile.ZipInfo(part, (2026, 11, 3, 9, 12, 0)), text)


W = 'xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"'
P = "<w:p><w:r><w:t>%s</w:t></w:r></w:p>"
docm("Invoice-2026-11.docm", [
    ("[Content_Types].xml", '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>'),
    ("docProps/core.xml",
     '<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" '
     'xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/">'
     "<dc:creator>Accounts</dc:creator><cp:lastModifiedBy>user7</cp:lastModifiedBy>"
     "<dcterms:modified>2026-11-03T09:12:00Z</dcterms:modified></cp:coreProperties>"),
    ("word/document.xml",
     f"<w:document {W}><w:body>"
     + P % "Invoice 2026-11"
     + P % "Please enable content to see the amount due."
     + "<w:p><w:r><w:rPr><w:vanish/></w:rPr><w:t>ref 4471-B, do not forward</w:t></w:r></w:p>"
     + P % "Thank you for your business."
     + "</w:body></w:document>"),
    ("word/_rels/settings.xml.rels",
     '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
     '<Relationship Id="r1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/attachedTemplate" '
     'Target="http://files.invoices.example/t.dotm" TargetMode="External"/></Relationships>'),
    ("word/vbaProject.bin", "x"),
])
# A program that does nothing, without PIE, RELRO or a canary, its stack
# able to run code.
exe = os.path.join(out, "updater")
subprocess.run(["cc", "-x", "c", "-", "-o", exe, "-no-pie", "-fno-stack-protector",
                "-Wl,-z,execstack", "-Wl,-z,norelro", "-w"],
               input=b"int main(void){return 0;}", check=True)
for name, size in [("statement.pdf", 48213), ("photo.jpg", 381220), ("notes.txt", 912),
                   ("receipt.pdf.exe", 20480)]:
    with open(os.path.join(out, name), "wb") as f:
        f.write(bytes(size))
with open(os.path.join(out, "sync.sh"), "w") as f:
    f.write("#!/bin/sh\necho done\n")
os.chmod(os.path.join(out, "sync.sh"), 0o4755)
os.chmod(os.path.join(out, "notes.txt"), 0o666)
# A link to nothing: no scene can open what it points at.
os.symlink("/srv/payroll/2026.db", os.path.join(out, "payroll.db"))
