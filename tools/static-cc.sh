#!/bin/sh
# The compiler of C for a nuni that is published: all of the C library goes into the program, so that it runs on any Linux.
#
#   NUNI_CC=tools/static-cc.sh nuni build --release
exec cc "$@" -static
