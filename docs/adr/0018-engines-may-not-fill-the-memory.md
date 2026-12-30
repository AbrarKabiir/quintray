# 18. The PDF engines may not fill the memory

A PDF of one megabyte can unpack to a thousand, or ask for a picture of 100,000 by 100,000 points. The program that reads it asks Windows for the memory, and Windows gives it until the whole PC stands still. Our own programs would survive that. The person's other work might not.

I looked at three ways:

- **Count in our own code.** We could refuse files with large numbers in them. But we would have to read the PDF before PDFium and qpdf do, and be cleverer than both.
- **Watch the memory and stop the engine.** A program can take several gigabytes between two looks.
- **Let Windows hold the limit.** A job object can carry `JOB_OBJECT_LIMIT_PROCESS_MEMORY`. What goes beyond is refused at once, by the part of Windows that hands the memory out.

**The third one.** `quintray-pages` gets 2 GB and qpdf gets 3 GB. Both are many times what real papers need, and a PC with 8 GB survives them. An engine that hits the limit ends with an error, and the job says that the file cannot be read.

- It is needed. A PDF of 2 KB, in which each drawing contains the next one ten times, let PDFium take everything it could get. With the limit it is over after four seconds. One that unpacks to a gigabyte let qpdf take 3.6 GB.
- Quintray's engines are already in one job object, which ends them when Quintray ends. A process can be in a second one inside the first since Windows 8.
- The limit is set right after the start, not before it. In those few milliseconds an engine has not opened the file yet.
- FFmpeg, ImageMagick and Tesseract have no such limit here. A long 4K video needs a lot, and too low a limit would break honest files.
