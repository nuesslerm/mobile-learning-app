#!/bin/sh
echo "$*" >> tools.log
case $1 in
  version) echo 4.2.1 ;;
  sum) cksum < "$2" | cut -d ' ' -f 1 ;;
  rebuild) echo 'package 4.2.1' > package.txt; echo rebuilt ;;
  smoke) echo 'smoke: the start page answers 500'; exit 1 ;;
  publish) echo 4.2.1 > published.txt; echo published ;;
esac
