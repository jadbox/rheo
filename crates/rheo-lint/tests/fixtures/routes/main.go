package main

import "net/http"

func Routes() {
	http.HandleFunc("/health", health)
}

func health(w http.ResponseWriter, _ *http.Request) {
	w.WriteHeader(http.StatusOK)
}
