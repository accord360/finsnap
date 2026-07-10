apiVersion: networking.k8s.io/v1
kind: Ingress
metadata:
  name: finsnap
  namespace: ${K8S_NAMESPACE}
  annotations:
    nginx.ingress.kubernetes.io/proxy-body-size: "10m"
spec:
  ingressClassName: ${INGRESS_CLASS_NAME}
  rules:
    - host: ${WEB_HOST}
      http:
        paths:
          - path: /
            pathType: Prefix
            backend:
              service:
                name: finsnap-web
                port:
                  number: 80
    - host: ${API_HOST}
      http:
        paths:
          - path: /
            pathType: Prefix
            backend:
              service:
                name: finsnap-api
                port:
                  number: 3001

