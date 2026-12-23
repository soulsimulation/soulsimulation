// A stand-in process that keeps a list growing by this many MB a minute, to show that a memory run catches one (#8111).
const kept = [], bytes = (Number(process.argv[2]) * 1048576) / 60;
setInterval(() => kept.push(Buffer.alloc(bytes, 1)), 1000);
console.log('leaking');
