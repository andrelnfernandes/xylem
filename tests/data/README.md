Files made only for the tests of the certificate viewer (src/viewer/certs.rs):

- cert.pem and key.pem: a self-signed certificate and its key. The key protects
  nothing.
- chain.pem: a certificate and the test CA that issued it; leaf.csr: its request.
  Their keys were not kept.

For the tests of the table readers (src/viewer/table_worker/client.rs):

- book.xls: a sheet of three rows and three columns, written by LibreOffice
  Calc from a CSV (`soffice --headless --convert-to xls`). Nothing else here
  writes the old Excel format.
