# 17. Office may connect to Microsoft, and the person is asked first

Quintray makes no network call. But in my experiment Word opened five connections to Microsoft by itself while it turned a PDF into a document: signing in, settings, statistics. Quintray cannot switch that off without changing the person's own settings for Office. Without Word there is no good way from PDF to Word.

**This is the second written exception to the offline rule**, after ADR 11, and the answer to question 1 of the plan for 0.2.

- Before the first use Quintray says in one sentence that Office may connect to Microsoft by itself, and asks. Without a yes, Office is not started. The answer can be changed in the settings.
- If LibreOffice is there, Office files become PDFs without a question, because LibreOffice does not connect.
- What the file itself would fetch is cut. A document can name a picture or a template on a server, and Office would get it without asking. That tells the server who opened the document and when, and it has been used for attacks. In the copy that Office gets, such links point to nothing. Links that a person clicks stay.

The promise is now: Quintray and its own engines never connect. Office is watched apart, and the README says so. A picture that was only linked is missing in the PDF, and a note says that something was left out.
