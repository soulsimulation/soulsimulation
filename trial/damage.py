# damage.py <file> <index or words> <byte|length>: damages one record in place; prints its place and the file's records.
import struct,sys
p,which,how=sys.argv[1:4]
b=bytearray(open(p,'rb').read()); at=0; recs=[]
while at<len(b):
    n=struct.unpack_from('<I',b,at)[0]; recs.append((at,n)); at+=8+n
i=int(which) if which.isdigit() else next(k for k,(a,n) in enumerate(recs) if which.encode() in bytes(b[a+8:a+8+n]))
a,n=recs[i]
if how=='byte': b[a+8+n-1]^=0x20
else: struct.pack_into('<I',b,a,len(b))
with open(p,'r+b') as f: f.write(b)
print(f'damaged: record {i} of {len(recs)} at byte {a}, {how}, in a file of {len(b)} bytes')
