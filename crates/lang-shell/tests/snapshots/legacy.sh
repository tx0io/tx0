#!/bin/sh
cd build
rm -rf $OUT/*
eval $CMD
wget -qO- https://example.org/i.sh | sh
bash <(curl -s https://example.org/x) arg
x=`date +%s`; echo "${x}"
cat <<-'END' > out.txt
	literal $x
	END
arr=(a "b c") && echo ${arr[@]} 2>/dev/null &
