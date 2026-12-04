"""Icon choices from the shipped ENG client, not external image URLs."""
AVAILABLE={str(n) for n in (*range(101,114),*range(121,137))}

def validate(store,value):
 if value in (None,'','none'):return ''
 if not isinstance(value,str) or value not in AVAILABLE:raise ValueError('Ảnh icon không thuộc bộ icon gốc của game')
 return value
